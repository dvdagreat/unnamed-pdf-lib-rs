use drawing::{Drawing, Path, Transform};
use std::fmt;
use std::sync::Arc;

use harfrust::font::Blob;
use harfrust::font::charmap::Charmap;
use harfrust::{Font, GlyphId};
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider, Tag};

use crate::FontError;
use crate::color_glyph::read_color_glyph;
use crate::outline::read_outline;

/// One font file. Copies share the same data.
#[derive(Clone)]
pub struct FontFace(Arc<FaceData>);

struct FaceData {
    bytes: Blob,
    font: Font,
    metrics: FontMetrics,
    postscript_name: String,
    has_cff_outlines: bool,
    has_color_glyphs: bool,
}

/// Measurements for a font size of 1. Multiply by the font size to use them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontMetrics {
    pub units_per_em: f32,
    /// Distance from the baseline up to the top of the line.
    pub ascent: f32,
    /// Distance from the baseline down to the bottom of the line.
    pub descent: f32,
    pub line_gap: f32,
    pub cap_height: f32,
    pub italic_angle: f32,
    pub underline: Decoration,
    pub strikethrough: Decoration,
    /// Left, bottom, right and top of the box that fits every glyph.
    pub bounds: [f32; 4],
}

/// A line drawn along text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoration {
    /// Distance from the baseline up to the top of the line.
    pub offset: f32,
    pub thickness: f32,
}

impl FontFace {
    pub fn new(bytes: impl Into<Blob>) -> Result<Self, FontError> {
        let bytes = bytes.into();
        let font = Font::new(bytes.clone(), 0).ok_or(FontError::UnsupportedFormat)?;
        let tables = FontRef::new(&bytes).map_err(|_| FontError::UnsupportedFormat)?;
        if !is_complete(&tables) || !has_usable_names(&tables) {
            return Err(FontError::Incomplete);
        }
        let metrics = read_metrics(&tables);
        let postscript_name = read_postscript_name(&tables);
        let has_cff_outlines = tables.table_data(Tag::new(b"glyf")).is_none();
        let has_color_glyphs = tables.table_data(Tag::new(b"COLR")).is_some();
        Ok(Self(Arc::new(FaceData {
            bytes,
            font,
            metrics,
            postscript_name,
            has_cff_outlines,
            has_color_glyphs,
        })))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0.bytes
    }

    pub fn metrics(&self) -> &FontMetrics {
        &self.0.metrics
    }

    /// The width of a glyph for a font size of 1, before kerning.
    pub fn advance(&self, glyph: u16) -> f32 {
        let metrics = self.0.font.glyph_metrics();
        metrics.h_advance(GlyphId::from(glyph)) / self.0.metrics.units_per_em
    }

    /// The shape of a glyph for a font size of 1.
    pub fn outline(&self, glyph: u16) -> Path {
        let scale = 1.0 / self.0.metrics.units_per_em;
        read_outline(&self.0.bytes, skrifa::GlyphId::from(glyph))
            .transformed(Transform::scale(scale, scale))
    }

    /// Whether any glyph has its own colors, as in a font for emoji.
    pub fn has_color_glyphs(&self) -> bool {
        self.0.has_color_glyphs
    }

    /// The shapes of a glyph with their colors, in the units of the font.
    pub fn drawing(&self, glyph: u16) -> Drawing {
        read_color_glyph(&self.0.bytes, glyph)
    }

    /// Whether the glyphs are stored as CFF instead of TrueType outlines.
    pub fn has_cff_outlines(&self) -> bool {
        self.0.has_cff_outlines
    }

    pub fn postscript_name(&self) -> &str {
        &self.0.postscript_name
    }

    pub(crate) fn font(&self) -> &Font {
        &self.0.font
    }

    pub(crate) fn charmap(&self) -> Charmap<'_> {
        self.0.font.charmap()
    }
}

impl fmt::Debug for FontFace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("FontFace")
            .field(&self.postscript_name())
            .finish()
    }
}

/// Checks for the tables that shaping and PDF embedding need.
fn is_complete(font: &FontRef<'_>) -> bool {
    const REQUIRED: [&[u8; 4]; 5] = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp"];
    const TRUETYPE_OUTLINES: [&[u8; 4]; 2] = [b"glyf", b"loca"];
    const CFF_OUTLINES: [&[u8; 4]; 1] = [b"CFF "];

    let has_all = |tags: &[&[u8; 4]]| {
        tags.iter()
            .all(|tag| font.table_data(Tag::new(tag)).is_some())
    };
    has_all(&REQUIRED) && (has_all(&TRUETYPE_OUTLINES) || has_all(&CFF_OUTLINES))
}

/// Checks that each name ends inside of the part of the file that can be addressed.
fn has_usable_names(font: &FontRef<'_>) -> bool {
    let Ok(names) = font.name() else {
        return font.table_data(Tag::new(b"name")).is_none();
    };
    names.name_record().iter().all(|record| {
        let end = record.string_offset().to_u32() + u32::from(record.length());
        u16::try_from(end).is_ok()
    })
}

fn read_metrics(font: &FontRef<'_>) -> FontMetrics {
    const DEFAULT_THICKNESS: f32 = 0.05;
    const DEFAULT_UNDERLINE_OFFSET: f32 = -0.1;

    let metrics = font.metrics(Size::new(1.0), LocationRef::default());
    let bounds = metrics.bounds.unwrap_or_default();
    let decoration = |found: Option<skrifa::metrics::Decoration>, default_offset: f32| {
        let line = found.filter(|line| line.thickness > 0.0);
        Decoration {
            offset: line.map_or(default_offset, |line| line.offset),
            thickness: line.map_or(DEFAULT_THICKNESS, |line| line.thickness),
        }
    };
    let cap_height = metrics.cap_height.unwrap_or(metrics.ascent);

    FontMetrics {
        units_per_em: f32::from(metrics.units_per_em),
        ascent: metrics.ascent,
        descent: -metrics.descent,
        line_gap: metrics.leading.max(0.0),
        cap_height,
        italic_angle: metrics.italic_angle,
        underline: decoration(metrics.underline, DEFAULT_UNDERLINE_OFFSET),
        strikethrough: decoration(metrics.strikeout, cap_height / 2.0),
        bounds: [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max],
    }
}

fn read_postscript_name(font: &FontRef<'_>) -> String {
    let name: String = font
        .localized_strings(StringId::POSTSCRIPT_NAME)
        .english_or_first()
        .map(|name| name.chars().filter(char::is_ascii_graphic).collect())
        .unwrap_or_default();
    if name.is_empty() {
        "Unnamed".to_owned()
    } else {
        name
    }
}
