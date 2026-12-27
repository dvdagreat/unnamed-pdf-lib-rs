//! Stores each image once, however often it is used.

use std::collections::BTreeMap;

use document::Color;
use images::{Colors, Encoding, Image, ImageData, Orientation, Pixels};
use layout::PaintedImage;
use pdf_writer::types::Predictor;
use pdf_writer::{Filter, Finish, Name, Rect, Ref};

use crate::drawings::{GraphicsStates, ShapeWriter};
use crate::objects::ObjectWriter;
use crate::stream::compress;

const RGB: Name = Name(b"DeviceRGB");
const GRAY: Name = Name(b"DeviceGray");

#[derive(Default)]
pub(crate) struct UsedImages {
    used: BTreeMap<ImageKey, (Ref, Image)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ImageKey {
    id: u128,
    /// Red, green, blue and alpha, for drawings that take the color of the surrounding text.
    color: Option<[u8; 4]>,
}

impl UsedImages {
    pub(crate) fn id_for(&mut self, painted: &PaintedImage, next: &mut Ref) -> Ref {
        let takes_color = match painted.image.data() {
            ImageData::Pixels(_) => false,
            ImageData::Drawing(drawing) => drawing.uses_surrounding_color(),
        };
        let Color {
            red,
            green,
            blue,
            alpha,
        } = painted.color;
        let key = ImageKey {
            id: painted.image.id(),
            color: takes_color.then_some([red, green, blue, alpha]),
        };
        self.used
            .entry(key)
            .or_insert_with(|| (next.bump(), painted.image.clone()))
            .0
    }

    pub(crate) fn write(
        &self,
        pdf: &mut ObjectWriter,
        next: &mut Ref,
        states: &mut GraphicsStates,
    ) {
        for (key, (id, image)) in &self.used {
            match image.data() {
                ImageData::Pixels(pixels) => write_image(pdf, *id, pixels, next),
                ImageData::Drawing(drawing) => {
                    let color = key.color.map(|[red, green, blue, alpha]| {
                        Color::rgb(red, green, blue).with_alpha(alpha)
                    });
                    ShapeWriter {
                        pdf,
                        next,
                        bounds: drawing.bounds,
                        surrounding: color,
                        states,
                    }
                    .write_form(*id, &drawing.shapes, false);
                }
            }
        }
    }
}

pub(crate) fn with_name<T>(image: Ref, use_name: impl FnOnce(Name) -> T) -> T {
    use_name(Name(format!("Image{}", image.get()).as_bytes()))
}

/// Maps the coordinates of an image to the place of `rect` on the page, in the order given.
pub(crate) fn placement(image: &Image, rect: Rect) -> Vec<[f32; 6]> {
    let (width, height) = (rect.x2 - rect.x1, rect.y2 - rect.y1);
    match image.data() {
        ImageData::Pixels(pixels) => std::iter::once([width, 0.0, 0.0, height, rect.x1, rect.y1])
            .chain(orientation_matrices(pixels.orientation))
            .collect(),
        ImageData::Drawing(drawing) => {
            let bounds = drawing.bounds;
            let (across, down) = (width / bounds.width(), height / bounds.height());
            vec![[
                across,
                0.0,
                0.0,
                -down,
                rect.x1 - bounds.min_x * across,
                rect.y2 + bounds.min_y * down,
            ]]
        }
    }
}

/// Turns the unit square, which every image fills, so that the image is the right way up.
fn orientation_matrices(orientation: Orientation) -> Vec<[f32; 6]> {
    let turn = match orientation.quarter_turns % 4 {
        1 => Some([0.0, -1.0, 1.0, 0.0, 0.0, 1.0]),
        2 => Some([-1.0, 0.0, 0.0, -1.0, 1.0, 1.0]),
        3 => Some([0.0, 1.0, -1.0, 0.0, 1.0, 0.0]),
        _ => None,
    };
    let mirror = orientation
        .is_mirrored
        .then_some([-1.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
    turn.into_iter().chain(mirror).collect()
}

fn write_image(pdf: &mut ObjectWriter, id: Ref, image: &Pixels, next: &mut Ref) {
    let (width, height) = (as_number(image.width), as_number(image.height));
    let alpha_id = image.alpha.as_ref().map(|alpha| {
        let alpha_id = next.bump();
        let mut mask = pdf.object().image_xobject(alpha_id, alpha);
        mask.filter(Filter::FlateDecode);
        mask.decode_parms()
            .predictor(Predictor::PngOptimum)
            .columns(width);
        mask.width(width)
            .height(height)
            .color_space_name(GRAY)
            .bits_per_component(8);
        alpha_id
    });

    let channels = match image.colors {
        Colors::Gray => 1,
        Colors::Rgb | Colors::Palette(_) => 3,
    };
    let profile_id = image.profile.as_ref().map(|profile| {
        let profile_id = next.bump();
        pdf.object()
            .icc_profile(profile_id, &compress(profile.bytes()))
            .n(channels)
            .filter(Filter::FlateDecode);
        profile_id
    });

    let bits = i32::from(image.bits_per_channel);
    let mut object = pdf.object().image_xobject(id, &image.data);
    match image.encoding {
        Encoding::Jpeg => {
            object.filter(Filter::DctDecode);
        }
        Encoding::Rows => {
            let stored_channels = if matches!(image.colors, Colors::Palette(_)) {
                1
            } else {
                channels
            };
            object.filter(Filter::FlateDecode);
            object
                .decode_parms()
                .predictor(Predictor::PngOptimum)
                .colors(stored_channels)
                .bits_per_component(bits)
                .columns(width);
        }
    }
    object.width(width).height(height).bits_per_component(bits);
    match (&image.colors, profile_id) {
        (Colors::Palette(palette), _) => {
            let last = as_number(u32::try_from(palette.len() / 3).unwrap_or(0)) - 1;
            object.color_space().indexed(RGB, last, palette);
        }
        (_, Some(profile)) => object.color_space().icc_based(profile),
        (Colors::Gray, None) => {
            object.color_space_name(GRAY);
        }
        (Colors::Rgb, None) => {
            object.color_space_name(RGB);
        }
    }
    if let Some(alpha) = alpha_id {
        object.s_mask(alpha);
    }
    object.finish();
}

fn as_number(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
