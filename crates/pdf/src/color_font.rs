//! Embeds glyphs with their own colors, such as emoji.
//!
//! They become Type 3 fonts, whose glyphs are drawings. So emoji stay text that
//! can be copied, searched and read aloud.

use std::collections::{BTreeMap, HashMap};

use drawing::{Bounds, Drawing};
use pdf_writer::types::{FontFlags, UnicodeCmap};
use pdf_writer::{Finish, Name, Rect, Ref};
use text::{FontFace, FontId, Fonts};

use crate::WriteError;
use crate::drawings::{GraphicsStates, Objects, ShapeWriter};
use crate::font::IDENTITY;
use crate::objects::ObjectWriter;
use crate::stream::{compress, compressed_stream};

/// The color fonts that a document uses.
pub(crate) struct UsedColorFonts<'a> {
    available: &'a Fonts,
    used: BTreeMap<FontId, ColorFont>,
}

/// The glyphs of one font. A Type 3 font holds up to 256, so there can be several.
#[derive(Default)]
struct ColorFont {
    parts: Vec<Part>,
    codes: HashMap<Code, ColorGlyph>,
}

struct Part {
    reference: Ref,
    codes: Vec<Code>,
}

/// A glyph and the text it stands for.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Code {
    glyph: u16,
    text: String,
}

/// How a page refers to a glyph.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ColorGlyph {
    pub(crate) font: Ref,
    pub(crate) code: u8,
}

impl<'a> UsedColorFonts<'a> {
    pub(crate) fn new(available: &'a Fonts) -> Self {
        Self {
            available,
            used: BTreeMap::new(),
        }
    }

    pub(crate) fn contains(&self, id: FontId) -> bool {
        self.available
            .face(id)
            .is_some_and(FontFace::has_color_glyphs)
    }

    pub(crate) fn glyph_for(
        &mut self,
        id: FontId,
        glyph: u16,
        text: &str,
        next: &mut Ref,
    ) -> ColorGlyph {
        let font = self.used.entry(id).or_default();
        let code = Code {
            glyph,
            text: text.to_owned(),
        };
        if let Some(&known) = font.codes.get(&code) {
            return known;
        }
        let found = font.add(code.clone(), next);
        font.codes.insert(code, found);
        found
    }

    pub(crate) fn write(
        &self,
        pdf: &mut ObjectWriter,
        next: &mut Ref,
        states: &mut GraphicsStates,
    ) -> Result<(), WriteError> {
        for (&id, font) in &self.used {
            let face = self.available.face(id).ok_or(WriteError::UnknownFont)?;
            for part in &font.parts {
                write_part(pdf, face, part, next, states);
            }
        }
        Ok(())
    }
}

impl ColorFont {
    fn add(&mut self, code: Code, next: &mut Ref) -> ColorGlyph {
        let place = self
            .parts
            .last()
            .and_then(|part| u8::try_from(part.codes.len()).ok());
        if let (Some(place), Some(part)) = (place, self.parts.last_mut()) {
            part.codes.push(code);
            return ColorGlyph {
                font: part.reference,
                code: place,
            };
        }
        let reference = next.bump();
        self.parts.push(Part {
            reference,
            codes: vec![code],
        });
        ColorGlyph {
            font: reference,
            code: 0,
        }
    }
}

fn write_part(
    pdf: &mut ObjectWriter,
    face: &FontFace,
    part: &Part,
    next: &mut Ref,
    states: &mut GraphicsStates,
) {
    let units_per_em = face.metrics().units_per_em;
    let mut objects = Objects::default();
    let mut bounds = Bounds::default();
    let mut glyphs = Vec::with_capacity(part.codes.len());
    for code in &part.codes {
        let drawing = face.drawing(code.glyph);
        bounds = drawing.bounds;
        let width = face.advance(code.glyph) * units_per_em;
        glyphs.push((
            write_glyph(pdf, &drawing, width, &mut objects, next, states),
            width,
        ));
    }

    let descriptor = next.bump();
    let to_unicode = next.bump();
    let names: Vec<String> = (0..glyphs.len()).map(|code| format!("g{code}")).collect();
    let last = u8::try_from(glyphs.len().saturating_sub(1)).unwrap_or(u8::MAX);
    let bbox = Rect::new(bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y);

    let mut font = pdf.object().type3_font(part.reference);
    font.bbox(bbox)
        .matrix([1.0 / units_per_em, 0.0, 0.0, 1.0 / units_per_em, 0.0, 0.0])
        .first_char(0)
        .last_char(last)
        .widths(glyphs.iter().map(|&(_, width)| width))
        .font_descriptor(descriptor)
        .to_unicode(to_unicode);
    font.encoding_custom()
        .differences()
        .consecutive(0, names.iter().map(|name| Name(name.as_bytes())));
    let mut procedures = font.char_procs();
    for (name, &(id, _)) in names.iter().zip(&glyphs) {
        procedures.pair(Name(name.as_bytes()), id);
    }
    procedures.finish();
    objects.write(&mut font.resources());
    font.finish();

    write_descriptor(pdf, descriptor, face, bbox);
    let mut map = UnicodeCmap::<u8>::new(Name(b"Custom"), IDENTITY);
    for (code, Code { text, .. }) in (0..=u8::MAX).zip(&part.codes) {
        map.pair_with_multiple(code, text.chars());
    }
    compressed_stream(pdf.object(), to_unicode, &compress(&map.finish()));
}

fn write_glyph(
    pdf: &mut ObjectWriter,
    drawing: &Drawing,
    width: f32,
    objects: &mut Objects,
    next: &mut Ref,
    states: &mut GraphicsStates,
) -> Ref {
    let id = next.bump();
    let mut writer = ShapeWriter {
        pdf: &mut *pdf,
        next,
        bounds: drawing.bounds,
        surrounding: None,
        states,
    };
    let instructions = writer.draw_glyph(&drawing.shapes, width, objects);
    compressed_stream(pdf.object(), id, &compress(&instructions));
    id
}

fn write_descriptor(pdf: &mut ObjectWriter, id: Ref, face: &FontFace, bbox: Rect) {
    let metrics = face.metrics();
    let units = metrics.units_per_em;
    pdf.object()
        .font_descriptor(id)
        .name(Name(face.postscript_name().as_bytes()))
        .flags(FontFlags::SYMBOLIC)
        .bbox(bbox)
        .italic_angle(metrics.italic_angle)
        .ascent(metrics.ascent * units)
        .descent(-metrics.descent * units)
        .cap_height(metrics.cap_height * units)
        .stem_v(0.0);
}
