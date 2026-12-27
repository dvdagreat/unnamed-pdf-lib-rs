//! Collects the glyphs a document uses and embeds only those.

use std::collections::{BTreeMap, HashMap};

use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Finish, Name, Rect, Ref, Str};
use subsetter::GlyphRemapper;
use text::{FontFace, FontId, Fonts};
use xxhash_rust::xxh3::xxh3_64;

use crate::WriteError;
use crate::objects::ObjectWriter;
use crate::stream::{compress, compressed_stream};

pub(crate) const IDENTITY: SystemInfo = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
};
const CFF_TABLE: [u8; 4] = *b"CFF ";

/// PDF measures glyphs in thousandths of the font size.
pub(crate) const UNITS_PER_SIZE: f32 = 1000.0;

/// The fonts that a document uses.
pub(crate) struct UsedFonts<'a> {
    available: &'a Fonts,
    used: BTreeMap<FontId, UsedFont<'a>>,
}

/// The part of a font that a document uses.
///
/// Text refers to glyphs by codes. A glyph that stands for different text in
/// different places gets a code for each, so copying and searching work.
pub(crate) struct UsedFont<'a> {
    pub(crate) reference: Ref,
    face: &'a FontFace,
    glyphs: GlyphRemapper,
    codes: Vec<Code>,
    codes_of_glyph: HashMap<u16, Vec<u16>>,
}

struct Code {
    /// Number of the glyph in the complete font.
    glyph: u16,
    text: String,
}

impl<'a> UsedFonts<'a> {
    pub(crate) fn new(available: &'a Fonts) -> Self {
        Self {
            available,
            used: BTreeMap::new(),
        }
    }

    pub(crate) fn get(
        &mut self,
        id: FontId,
        next: &mut Ref,
    ) -> Result<&mut UsedFont<'a>, WriteError> {
        let face = self.available.face(id).ok_or(WriteError::UnknownFont)?;
        Ok(self
            .used
            .entry(id)
            .or_insert_with(|| UsedFont::new(face, next.bump())))
    }

    pub(crate) fn write(&self, pdf: &mut ObjectWriter, next: &mut Ref) -> Result<(), WriteError> {
        self.used
            .values()
            .try_for_each(|font| font.write(pdf, next))
    }
}

impl<'a> UsedFont<'a> {
    fn new(face: &'a FontFace, reference: Ref) -> Self {
        let missing_glyph = Code {
            glyph: 0,
            text: String::new(),
        };
        Self {
            reference,
            face,
            glyphs: GlyphRemapper::new(),
            codes: vec![missing_glyph],
            codes_of_glyph: HashMap::new(),
        }
    }

    pub(crate) fn advance(&self, glyph: u16) -> f32 {
        self.face.advance(glyph)
    }

    /// Returns the code for a glyph that stands for `text`.
    ///
    /// A CFF font can hold only one code for each glyph, so there the result is
    /// nothing when the glyph already stands for other text.
    pub(crate) fn code_for(&mut self, glyph: u16, text: &str) -> Option<u16> {
        let known = self
            .codes_of_glyph
            .get(&glyph)
            .map_or(&[][..], Vec::as_slice);
        let matching = known
            .iter()
            .copied()
            .find(|&code| is_same_text(&self.codes[usize::from(code)].text, text));
        if matching.is_some() {
            return matching;
        }
        if self.face.has_cff_outlines() && !known.is_empty() {
            return None;
        }
        self.add_code(glyph, text)
    }

    /// Returns a code for a glyph regardless of the text it stands for.
    pub(crate) fn any_code(&mut self, glyph: u16, text: &str) -> Option<u16> {
        let known = self
            .codes_of_glyph
            .get(&glyph)
            .and_then(|codes| codes.first());
        known.copied().or_else(|| self.add_code(glyph, text))
    }

    fn add_code(&mut self, glyph: u16, text: &str) -> Option<u16> {
        let code = u16::try_from(self.codes.len()).ok()?;
        self.glyphs.remap(glyph);
        self.codes.push(Code {
            glyph,
            text: text.to_owned(),
        });
        self.codes_of_glyph.entry(glyph).or_default().push(code);
        Some(code)
    }

    fn write(&self, pdf: &mut ObjectWriter, next: &mut Ref) -> Result<(), WriteError> {
        let subset = subsetter::subset(self.face.bytes(), 0, &self.glyphs)
            .map_err(|_| WriteError::UnsupportedFont(self.face.postscript_name().to_owned()))?;
        let cff = find_table(&subset, CFF_TABLE);
        let glyph_map = cff.is_none().then(|| next.bump());
        let base_name = format!("{}+{}", subset_tag(&subset), self.face.postscript_name());

        let descendant = next.bump();
        let descriptor = next.bump();
        let file = next.bump();
        let to_unicode = next.bump();

        // CFF fonts that are used by glyph number carry the encoding in their name.
        let outer_name = match cff {
            Some(_) => format!("{base_name}-Identity-H"),
            None => base_name.clone(),
        };
        pdf.object()
            .type0_font(self.reference)
            .base_font(Name(outer_name.as_bytes()))
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(descendant)
            .to_unicode(to_unicode);

        self.write_cid_font(pdf, descendant, descriptor, &base_name, glyph_map);
        if let Some(id) = glyph_map {
            compressed_stream(pdf.object(), id, &compress(&self.glyph_map()));
        }
        self.write_descriptor(pdf, descriptor, file, &base_name, cff.is_some());
        write_font_file(pdf, file, cff, &subset);
        self.write_unicode_map(pdf, to_unicode);
        Ok(())
    }

    fn write_cid_font(
        &self,
        pdf: &mut ObjectWriter,
        id: Ref,
        descriptor: Ref,
        base_name: &str,
        glyph_map: Option<Ref>,
    ) {
        let mut font = pdf.object().cid_font(id);
        font.subtype(match glyph_map {
            Some(_) => CidFontType::Type2,
            None => CidFontType::Type0,
        });
        font.base_font(Name(base_name.as_bytes()))
            .system_info(IDENTITY)
            .font_descriptor(descriptor)
            .default_width(0.0);
        if let Some(map) = glyph_map {
            font.cid_to_gid_map_stream(map);
        }
        let widths = self
            .codes
            .iter()
            .map(|code| self.face.advance(code.glyph) * UNITS_PER_SIZE);
        font.widths().consecutive(0, widths);
    }

    /// Lists the glyph in the embedded font for each code.
    fn glyph_map(&self) -> Vec<u8> {
        self.codes
            .iter()
            .flat_map(|code| self.glyphs.get(code.glyph).unwrap_or(0).to_be_bytes())
            .collect()
    }

    fn write_descriptor(
        &self,
        pdf: &mut ObjectWriter,
        id: Ref,
        file: Ref,
        base_name: &str,
        is_cff: bool,
    ) {
        /// PDF requires a stem width, but fonts do not store one and viewers ignore it.
        const TYPICAL_STEM_WIDTH: f32 = 80.0;

        let metrics = self.face.metrics();
        let [left, bottom, right, top] = metrics.bounds.map(|value| value * UNITS_PER_SIZE);
        let mut flags = FontFlags::SYMBOLIC;
        flags.set(FontFlags::ITALIC, metrics.italic_angle != 0.0);

        let mut descriptor = pdf.object().font_descriptor(id);
        descriptor
            .name(Name(base_name.as_bytes()))
            .flags(flags)
            .bbox(Rect::new(left, bottom, right, top))
            .italic_angle(metrics.italic_angle)
            .ascent(metrics.ascent * UNITS_PER_SIZE)
            .descent(-metrics.descent * UNITS_PER_SIZE)
            .cap_height(metrics.cap_height * UNITS_PER_SIZE)
            .stem_v(TYPICAL_STEM_WIDTH);
        if is_cff {
            descriptor.font_file3(file);
        } else {
            descriptor.font_file2(file);
        }
    }

    /// Lets viewers copy, search and read the text.
    fn write_unicode_map(&self, pdf: &mut ObjectWriter, id: Ref) {
        let mut map = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
        for (code, Code { text, .. }) in (0_u16..).zip(&self.codes).skip(1) {
            map.pair_with_multiple(code, text.chars());
        }
        compressed_stream(pdf.object(), id, &compress(&map.finish()));
    }
}

/// Different kinds of spaces count as the same text.
fn is_same_text(left: &str, right: &str) -> bool {
    let is_space = |text: &str| !text.is_empty() && text.chars().all(char::is_whitespace);
    left == right || (is_space(left) && is_space(right))
}

fn write_font_file(pdf: &mut ObjectWriter, id: Ref, cff: Option<&[u8]>, subset: &[u8]) {
    let data = cff.unwrap_or(subset);
    let compressed = compress(data);
    let mut stream = compressed_stream(pdf.object(), id, &compressed);
    if cff.is_some() {
        stream.pair(Name(b"Subtype"), Name(b"CIDFontType0C"));
    } else {
        stream.pair(
            Name(b"Length1"),
            i32::try_from(data.len()).unwrap_or(i32::MAX),
        );
    }
    stream.finish();
}

/// Six letters that tell apart different subsets of the same font.
fn subset_tag(subset: &[u8]) -> String {
    const LETTERS: u64 = 26;

    let mut rest = xxh3_64(subset);
    (0..6)
        .map(|_| {
            let letter = u8::try_from(rest % LETTERS).unwrap_or_default();
            rest /= LETTERS;
            char::from(b'A' + letter)
        })
        .collect()
}

fn find_table(font: &[u8], tag: [u8; 4]) -> Option<&[u8]> {
    const HEADER_LENGTH: usize = 12;
    const RECORD_LENGTH: usize = 16;

    let read_u32 = |bytes: &[u8]| -> Option<usize> {
        usize::try_from(u32::from_be_bytes(bytes.try_into().ok()?)).ok()
    };
    let record = font
        .get(HEADER_LENGTH..)?
        .as_chunks::<RECORD_LENGTH>()
        .0
        .iter()
        .take(usize::from(u16::from_be_bytes([
            *font.get(4)?,
            *font.get(5)?,
        ])))
        .find(|record| record.starts_with(&tag))?;
    let start = read_u32(&record[8..12])?;
    let length = read_u32(&record[12..16])?;
    font.get(start..start.checked_add(length)?)
}
