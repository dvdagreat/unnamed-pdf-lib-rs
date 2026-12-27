//! Places the components of a document on pages.

mod error;
mod flow;
mod geometry;
mod page;
mod paint;

use document::Document;

pub use error::LayoutError;
pub use geometry::{Rect, Size};
pub use page::Page;
pub use paint::{PaintItem, PaintedBorder, PaintedBox, Radii};

/// Turns a document into pages that are ready to be drawn.
pub fn layout(document: &Document) -> Result<Vec<Page>, LayoutError> {
    if document.sections.is_empty() {
        return Err(LayoutError::NoSections);
    }
    document.sections.iter().map(page::layout_section).collect()
}
