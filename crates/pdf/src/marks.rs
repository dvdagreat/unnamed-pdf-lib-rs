//! Draws accents, dots and vowel signs as shapes that any page can reuse.
//!
//! The letter next to a mark already stands for the text of both. If the mark
//! were text too, viewers would add stray characters or spaces when copying.

use std::collections::BTreeMap;

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use text::{FontFace, FontId, Fonts, OutlineStep};

use crate::WriteError;
use crate::font::UNITS_PER_SIZE;
use crate::stream::compress;

/// A mark that a run of text needs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedMark {
    pub(crate) glyph: u16,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

#[derive(Default)]
pub(crate) struct MarkShapes {
    ids: BTreeMap<(FontId, u16), Ref>,
}

impl MarkShapes {
    pub(crate) fn id_for(&mut self, font: FontId, glyph: u16, next: &mut Ref) -> Ref {
        *self.ids.entry((font, glyph)).or_insert_with(|| next.bump())
    }

    pub(crate) fn write(&self, pdf: &mut Pdf, fonts: &Fonts) -> Result<(), WriteError> {
        for (&(font, glyph), &id) in &self.ids {
            let face = fonts.face(font).ok_or(WriteError::UnknownFont)?;
            write_shape(pdf, id, face, glyph);
        }
        Ok(())
    }
}

pub(crate) fn with_name<T>(shape: Ref, use_name: impl FnOnce(Name) -> T) -> T {
    use_name(Name(format!("Mark{}", shape.get()).as_bytes()))
}

fn write_shape(pdf: &mut Pdf, id: Ref, face: &FontFace, glyph: u16) {
    let mut content = Content::new();
    let scale = |[x, y]: [f32; 2]| [x * UNITS_PER_SIZE, y * UNITS_PER_SIZE];
    for step in face.outline(glyph) {
        match step {
            OutlineStep::MoveTo(point) => {
                let [x, y] = scale(point);
                content.move_to(x, y);
            }
            OutlineStep::LineTo(point) => {
                let [x, y] = scale(point);
                content.line_to(x, y);
            }
            OutlineStep::CurveTo(points) => {
                let [[x1, y1], [x2, y2], [x, y]] = points.map(scale);
                content.cubic_to(x1, y1, x2, y2, x, y);
            }
            OutlineStep::Close => {
                content.close_path();
            }
        }
    }
    content.fill_nonzero();

    let [left, bottom, right, top] = face.metrics().bounds.map(|value| value * UNITS_PER_SIZE);
    let compressed = compress(&content.finish());
    let mut form = pdf.form_xobject(id, &compressed);
    form.filter(pdf_writer::Filter::FlateDecode);
    form.bbox(Rect::new(left, bottom, right, top));
    form.resources();
    form.finish();
}
