//! Draws accents, dots and vowel signs as shapes that any page can reuse.
//!
//! The letter next to a mark already stands for the text of both. If the mark
//! were text too, viewers would add stray characters or spaces when copying.

use std::collections::BTreeMap;

use drawing::Transform;
use pdf_writer::{Content, Finish, Name, Rect, Ref};
use text::{FontFace, FontId, Fonts};

use crate::WriteError;
use crate::font::UNITS_PER_SIZE;
use crate::objects::ObjectWriter;
use crate::path::add_path;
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

    pub(crate) fn write(&self, pdf: &mut ObjectWriter, fonts: &Fonts) -> Result<(), WriteError> {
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

fn write_shape(pdf: &mut ObjectWriter, id: Ref, face: &FontFace, glyph: u16) {
    let mut content = Content::new();
    let scale = Transform::scale(UNITS_PER_SIZE, UNITS_PER_SIZE);
    add_path(&mut content, &face.outline(glyph).transformed(scale));
    content.fill_nonzero();

    let [left, bottom, right, top] = face.metrics().bounds.map(|value| value * UNITS_PER_SIZE);
    let compressed = compress(&content.finish());
    let mut form = pdf.object().form_xobject(id, &compressed);
    form.filter(pdf_writer::Filter::FlateDecode);
    form.bbox(Rect::new(left, bottom, right, top));
    form.resources();
    form.finish();
}
