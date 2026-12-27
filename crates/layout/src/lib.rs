//! Places the components of a document on pages.

mod canvas;
mod error;
mod fragment;
mod geometry;
mod page;
mod paint;
mod repeat;
mod style;
mod text_block;
mod tree;

use document::Document;
use text::Fonts;

use canvas::TextIds;
use page::layout_section;
use repeat::RepeatedItems;
use text_block::{PageNumbers, TextContext};

pub use error::LayoutError;
pub use geometry::{Rect, Size};
pub use page::Page;
pub use paint::{
    PaintItem, PaintedBorder, PaintedBox, PaintedLine, PaintedRun, PaintedText, Radii,
    RotatedItems, TextRole,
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
        repeated: None,
    };
    let mut text_ids = TextIds::default();
    let sections = document
        .sections
        .iter()
        .map(|section| layout_section(section, context, &mut text_ids))
        .collect::<Result<Vec<_>, _>>()?;

    let count = sections.iter().map(|section| section.pages.len()).sum();
    let mut pages = Vec::with_capacity(count);
    for section in sections {
        let mut repeated = RepeatedItems::new(document.watermark.as_ref(), &section, context);
        for items in section.pages {
            let numbers = PageNumbers {
                current: pages.len() + 1,
                count,
            };
            let mut all_items = repeated.on_page(numbers, &mut text_ids)?;
            all_items.extend(items);
            pages.push(Page {
                size: section.frame.size,
                content: section.frame.content,
                background: section.background,
                items: all_items,
            });
        }
    }
    Ok(pages)
}
