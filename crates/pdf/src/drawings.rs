//! Writes vector drawings as objects that any page can reuse.

use std::collections::BTreeMap;

use document::Color as TextColor;
use drawing::{
    Blend, Bounds, Clip, Color, Fill, Gradient, Group, Mask, MaskKind, Paint, Path, Shape,
};
use pdf_writer::types::{BlendMode, MaskType};
use pdf_writer::writers::Resources;
use pdf_writer::{Content, Filter, Finish, Name, Rect, Ref};

use crate::gradients::{self, Channel};
use crate::objects::ObjectWriter;
use crate::path::add_path;
use crate::stream::compress;

/// Positions are this many times finer than the longest side, which looks exact on a full page.
const SMALLEST_DETAILS: f32 = 10_000.0;

/// Drawing instructions and the objects they refer to.
struct Canvas {
    content: Content,
    /// Shorter numbers make smaller files.
    steps_per_unit: f32,
    objects: Objects,
}

/// The objects that a stream uses. Their names are made from their numbers.
#[derive(Default)]
pub(crate) struct Objects {
    states: Vec<Ref>,
    shadings: Vec<Ref>,
    forms: Vec<Ref>,
}

/// Turns shapes into drawing instructions.
pub(crate) struct ShapeWriter<'a> {
    pub(crate) pdf: &'a mut ObjectWriter,
    pub(crate) next: &'a mut Ref,
    pub(crate) bounds: Bounds,
    /// The color of the surrounding text. Without it, the viewer keeps the current color.
    pub(crate) surrounding: Option<TextColor>,
    pub(crate) states: &'a mut GraphicsStates,
}

/// Settings that shapes share, such as how transparent they are.
#[derive(Default)]
pub(crate) struct GraphicsStates(BTreeMap<StateKey, Ref>);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct StateKey {
    /// In 1/1000.
    opacity: u16,
    blend: Blend,
    mask: Option<(Ref, bool)>,
}

impl GraphicsStates {
    pub(crate) fn write(&self, pdf: &mut ObjectWriter) {
        for (key, &id) in &self.0 {
            let opacity = f32::from(key.opacity) / 1000.0;
            let mut state = pdf.object().ext_graphics(id);
            state.non_stroking_alpha(opacity);
            if key.blend != Blend::Normal {
                state.blend_mode(blend_mode(key.blend));
            }
            if let Some((group, is_luminance)) = key.mask {
                state
                    .soft_mask()
                    .subtype(if is_luminance {
                        MaskType::Luminosity
                    } else {
                        MaskType::Alpha
                    })
                    .group(group);
            }
        }
    }
}

impl Canvas {
    fn new(bounds: Bounds, objects: Objects) -> Self {
        let longest = bounds.width().max(bounds.height());
        let decimals = (SMALLEST_DETAILS / longest).log10().ceil();
        Self {
            content: Content::new(),
            steps_per_unit: 10_f32.powf(decimals.max(0.0)),
            objects,
        }
    }

    fn add_path(&mut self, path: &Path) {
        add_path(&mut self.content, &path.rounded(self.steps_per_unit));
    }

    fn clip(&mut self, clip: &Clip) {
        self.add_path(&clip.path);
        if clip.is_even_odd {
            self.content.clip_even_odd();
        } else {
            self.content.clip_nonzero();
        }
        self.content.end_path();
    }

    fn use_state(&mut self, id: Ref) {
        with_name("State", id, |name| {
            self.content.set_parameters(name);
        });
        self.objects.states.push(id);
    }
}

impl Objects {
    pub(crate) fn write(mut self, resources: &mut Resources<'_>) {
        for list in [&mut self.states, &mut self.shadings, &mut self.forms] {
            list.sort_unstable();
            list.dedup();
        }
        write_names(resources.ext_g_states(), "State", &self.states);
        write_names(resources.shadings(), "Shading", &self.shadings);
        write_names(resources.x_objects(), "Form", &self.forms);
    }
}

fn write_names(mut names: pdf_writer::Dict<'_>, kind: &str, ids: &[Ref]) {
    for &id in ids {
        with_name(kind, id, |name| {
            names.pair(name, id);
        });
    }
}

fn with_name(kind: &str, id: Ref, use_name: impl FnOnce(Name)) {
    use_name(Name(format!("{kind}{}", id.get()).as_bytes()));
}

impl ShapeWriter<'_> {
    /// Returns the instructions for a glyph and adds what they refer to to `objects`.
    pub(crate) fn draw_glyph(
        &mut self,
        shapes: &[Shape],
        width: f32,
        objects: &mut Objects,
    ) -> Vec<u8> {
        let mut canvas = Canvas::new(self.bounds, std::mem::take(objects));
        canvas.content.start_color_glyph(width);
        self.draw_all(&mut canvas, shapes);
        *objects = canvas.objects;
        canvas.content.finish().to_vec()
    }

    pub(crate) fn write_form(&mut self, id: Ref, shapes: &[Shape], is_group: bool) {
        let mut canvas = Canvas::new(self.bounds, Objects::default());
        self.draw_all(&mut canvas, shapes);

        let instructions = compress(&canvas.content.finish());
        let mut form = self.pdf.object().form_xobject(id, &instructions);
        form.filter(Filter::FlateDecode);
        form.bbox(rect_of(self.bounds));
        if is_group {
            form.group()
                .transparency()
                .isolated(true)
                .color_space()
                .device_rgb();
        }
        canvas.objects.write(&mut form.resources());
        form.finish();
    }

    fn draw_all(&mut self, canvas: &mut Canvas, shapes: &[Shape]) {
        for shape in shapes {
            match shape {
                Shape::Fill(fill) => self.draw_fill(canvas, fill),
                Shape::Group(group) => self.draw_group(canvas, group),
            }
        }
    }

    fn draw_group(&mut self, canvas: &mut Canvas, group: &Group) {
        canvas.content.save_state();
        if let Some(clip) = &group.clip {
            canvas.clip(clip);
        }
        if group.is_isolated() {
            let mask = group.mask.as_ref().map(|mask| self.write_mask(mask));
            let state = self.state(group.opacity, group.blend, mask);
            canvas.use_state(state);
            let form = self.next.bump();
            self.write_form(form, &group.shapes, true);
            with_name("Form", form, |name| {
                canvas.content.x_object(name);
            });
            canvas.objects.forms.push(form);
        } else {
            self.draw_all(canvas, &group.shapes);
        }
        canvas.content.restore_state();
    }

    fn write_mask(&mut self, mask: &Mask) -> (Ref, bool) {
        let form = self.next.bump();
        self.write_form(form, &mask.shapes, true);
        (form, mask.kind == MaskKind::Luminance)
    }

    fn draw_fill(&mut self, canvas: &mut Canvas, fill: &Fill) {
        if fill.path.is_empty() {
            return;
        }
        let state = self.paint_state(&fill.paint, fill.opacity);
        let needs_restore = state.is_some() || matches!(fill.paint, Paint::Gradient(_));
        if needs_restore {
            canvas.content.save_state();
        }
        if let Some(state) = state {
            canvas.use_state(state);
        }
        match &fill.paint {
            Paint::Color(color) => {
                if let Some([red, green, blue]) = self.rgb(*color) {
                    canvas.content.set_fill_rgb(red, green, blue);
                }
                canvas.add_path(&fill.path);
                if fill.is_even_odd {
                    canvas.content.fill_even_odd();
                } else {
                    canvas.content.fill_nonzero();
                }
            }
            Paint::Gradient(gradient) => {
                canvas.clip(&Clip {
                    path: fill.path.clone(),
                    is_even_odd: fill.is_even_odd,
                });
                self.show_gradient(canvas, gradient, Channel::Color);
            }
        }
        if needs_restore {
            canvas.content.restore_state();
        }
    }

    /// Fills everything that is not clipped.
    fn show_gradient(&mut self, canvas: &mut Canvas, gradient: &Gradient, channel: Channel) {
        if gradient.transform.is_flat() {
            return;
        }
        let shading = self.next.bump();
        let surrounding = self.surrounding.unwrap_or(TextColor::BLACK);
        gradients::write(
            self.pdf.object().function_shading(shading),
            gradient,
            channel,
            surrounding,
        );
        canvas.content.transform(gradient.transform.0);
        with_name("Shading", shading, |name| {
            canvas.content.shading(name);
        });
        canvas.objects.shadings.push(shading);
    }

    /// The setting for a paint that is not fully opaque.
    fn paint_state(&mut self, paint: &Paint, opacity: f32) -> Option<Ref> {
        let (opacity, mask) = match paint {
            Paint::Color(Color::Surrounding) => {
                let color = self.surrounding.unwrap_or(TextColor::BLACK);
                (opacity * f32::from(color.alpha) / 255.0, None)
            }
            Paint::Color(Color::Rgb(_)) => (opacity, None),
            Paint::Gradient(gradient) => {
                let first = gradient.stops.first().map_or(1.0, |stop| stop.opacity);
                let is_even = gradient
                    .stops
                    .iter()
                    .all(|stop| (stop.opacity - first).abs() < 0.001);
                if is_even {
                    (opacity * first, None)
                } else {
                    (opacity, Some(self.write_gradient_mask(gradient)))
                }
            }
        };
        (opacity < 1.0 || mask.is_some()).then(|| self.state(opacity, Blend::Normal, mask))
    }

    /// PDF gradients have no transparency, so a second gradient in gray acts as a mask.
    fn write_gradient_mask(&mut self, gradient: &Gradient) -> (Ref, bool) {
        let mut canvas = Canvas::new(self.bounds, Objects::default());
        self.show_gradient(&mut canvas, gradient, Channel::Opacity);
        let instructions = compress(&canvas.content.finish());

        let id = self.next.bump();
        let mut form = self.pdf.object().form_xobject(id, &instructions);
        form.filter(Filter::FlateDecode);
        form.bbox(rect_of(self.bounds));
        form.group()
            .transparency()
            .isolated(true)
            .color_space()
            .device_gray();
        canvas.objects.write(&mut form.resources());
        form.finish();
        (id, true)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn state(&mut self, opacity: f32, blend: Blend, mask: Option<(Ref, bool)>) -> Ref {
        let key = StateKey {
            opacity: (opacity.clamp(0.0, 1.0) * 1000.0).round() as u16,
            blend,
            mask,
        };
        *self.states.0.entry(key).or_insert_with(|| self.next.bump())
    }

    /// Returns nothing when the viewer should keep the current color.
    fn rgb(&self, color: Color) -> Option<[f32; 3]> {
        match color {
            Color::Rgb(channels) => Some(channels.map(|channel| f32::from(channel) / 255.0)),
            Color::Surrounding => self.surrounding.map(gradients::rgb_of),
        }
    }
}

fn rect_of(bounds: Bounds) -> Rect {
    Rect::new(bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y)
}

const fn blend_mode(blend: Blend) -> BlendMode {
    match blend {
        Blend::Normal => BlendMode::Normal,
        Blend::Multiply => BlendMode::Multiply,
        Blend::Screen => BlendMode::Screen,
        Blend::Overlay => BlendMode::Overlay,
        Blend::Darken => BlendMode::Darken,
        Blend::Lighten => BlendMode::Lighten,
        Blend::ColorDodge => BlendMode::ColorDodge,
        Blend::ColorBurn => BlendMode::ColorBurn,
        Blend::HardLight => BlendMode::HardLight,
        Blend::SoftLight => BlendMode::SoftLight,
        Blend::Difference => BlendMode::Difference,
        Blend::Exclusion => BlendMode::Exclusion,
        Blend::Hue => BlendMode::Hue,
        Blend::Saturation => BlendMode::Saturation,
        Blend::Color => BlendMode::Color,
        Blend::Luminosity => BlendMode::Luminosity,
    }
}
