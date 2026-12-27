use std::ops::Range;

use harfrust::{
    Buffer, BufferFlags, Direction, GlyphInfo, GlyphPosition, Language, ShapeOptions, ShaperFont,
};

use crate::itemize::Item;
use crate::{FontFace, Fonts, TextError};

/// A glyph with its measurements in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u16,
    /// Byte offset of the text this glyph stands for. See [`Glyph::text_start`].
    pub cluster: u32,
    pub advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
    /// Whether the text before `cluster` changes how this glyph looks.
    pub(crate) depends_on_previous: bool,
}

impl Glyph {
    /// A glyph that is not moved and does not depend on others.
    pub(crate) fn plain(id: u16, text_start: usize, advance: f32) -> Self {
        Self {
            id,
            cluster: as_cluster(text_start),
            advance,
            x_offset: 0.0,
            y_offset: 0.0,
            depends_on_previous: false,
        }
    }

    /// Byte offset of the text this glyph stands for.
    pub fn text_start(&self) -> usize {
        self.cluster as usize
    }
}

/// Shapes text and reuses its buffer between calls.
pub(crate) struct Shaper {
    buffer: Buffer,
    language: Option<Language>,
}

impl Shaper {
    pub(crate) fn new(language: Option<&str>) -> Self {
        Self {
            buffer: Buffer::new(),
            language: language.and_then(|tag| tag.parse().ok()),
        }
    }

    /// Returns the glyphs of `range` from left to right as they appear on the page.
    pub(crate) fn shape(
        &mut self,
        text: &str,
        range: Range<usize>,
        item: &Item,
        fonts: &Fonts,
    ) -> Result<Vec<Glyph>, TextError> {
        let face = fonts.face(item.font).ok_or(TextError::NoFonts)?;
        self.fill_buffer(text, range.clone(), item);
        let font = ShaperFont::new(face.font());
        harfrust::shape(&font, &mut self.buffer, ShapeOptions::new())?;

        let scale = item.size / face.metrics().units_per_em;
        let infos = self.buffer.glyph_infos();
        let mut glyphs = Vec::with_capacity(infos.len());
        for (info, position) in infos.iter().zip(self.buffer.glyph_positions()) {
            let glyph = to_glyph(info, position, scale)
                .or_else(|| question_mark(info, face, item.size))
                .ok_or_else(|| missing_character(text, range.clone(), info))?;
            glyphs.push(glyph);
        }
        Ok(glyphs)
    }

    fn fill_buffer(&mut self, text: &str, range: Range<usize>, item: &Item) {
        self.buffer.reset();
        self.buffer
            .set_flags(BufferFlags::REMOVE_DEFAULT_IGNORABLES);
        self.buffer.set_pre_context(&text[..range.start]);
        if let Some(replacement) = item.replacement {
            self.buffer
                .push(u32::from(replacement), as_cluster(range.start));
        } else {
            for (offset, character) in text[range.clone()].char_indices() {
                self.buffer
                    .push(u32::from(character), as_cluster(range.start + offset));
            }
        }
        self.buffer.set_post_context(&text[range.end..]);
        self.buffer.set_script(Some(item.script));
        self.buffer.set_direction(if item.level.is_rtl() {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        self.buffer.set_language(self.language.clone());
    }
}

fn as_cluster(offset: usize) -> u32 {
    u32::try_from(offset).unwrap_or(u32::MAX)
}

#[allow(clippy::cast_precision_loss)]
fn to_glyph(info: &GlyphInfo, position: &GlyphPosition, scale: f32) -> Option<Glyph> {
    let id = u16::try_from(info.glyph_id).ok().filter(|&id| id != 0)?;
    Some(Glyph {
        id,
        cluster: info.cluster,
        advance: position.x_advance as f32 * scale,
        x_offset: position.x_offset as f32 * scale,
        y_offset: position.y_offset as f32 * scale,
        depends_on_previous: info.unsafe_to_break(),
    })
}

/// Stands for text that the font has but cannot shape.
fn question_mark(info: &GlyphInfo, face: &FontFace, size: f32) -> Option<Glyph> {
    let id = face.charmap().map_unicode('?')?;
    let id = u16::try_from(id.to_u32()).ok()?;
    let advance = face.advance(id) * size;
    Some(Glyph::plain(id, info.cluster as usize, advance))
}

fn missing_character(text: &str, range: Range<usize>, info: &GlyphInfo) -> TextError {
    let character = text[range.start.max(info.cluster as usize)..range.end]
        .chars()
        .next();
    TextError::MissingCharacter(character.map(String::from).unwrap_or_default())
}
