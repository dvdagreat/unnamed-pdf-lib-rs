//! Places the components of a document on pages.

mod canvas;
mod error;
mod fragment;
mod geometry;
mod page;
mod paint;
mod style;
mod text_block;
mod tree;

use document::Document;
use text::Fonts;

use canvas::TextIds;
use text_block::TextContext;

pub use error::LayoutError;
pub use geometry::{Rect, Size};
pub use page::Page;
pub use paint::{
    PaintItem, PaintedBorder, PaintedBox, PaintedLine, PaintedRun, PaintedText, Radii, TextRole,
};

/// Turns a document into pages that are ready to be drawn.
pub fn layout(document: &Document, fonts: &Fonts) -> Result<Vec<Page>, LayoutError> {
    if document.sections.is_empty() {
        return Err(LayoutError::NoSections);
    }
    let context = TextContext {
        fonts,
        style: &document.text_style,
        language: document.metadata.language.as_deref(),
    };
    let mut text_ids = TextIds::default();
    let mut pages = Vec::new();
    for section in &document.sections {
        pages.extend(page::layout_section(section, context, &mut text_ids)?);
    }
    Ok(pages)
}
