//! Places the components of a document on pages.

mod error;
mod geometry;
mod page;

use document::Document;

pub use error::LayoutError;
pub use geometry::{Rect, Size};
pub use page::Page;

/// Turns a document into pages that are ready to be drawn.
pub fn layout(document: &Document) -> Result<Vec<Page>, LayoutError> {
    if document.sections.is_empty() {
        return Err(LayoutError::NoSections);
    }
    document.sections.iter().map(page::layout_section).collect()
}
