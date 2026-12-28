//! Places the components of a document on pages.

mod canvas;
mod collect;
mod divider;
mod error;
mod fragment;
mod geometry;
mod link;
mod list;
mod nodes;
mod page;
mod paint;
mod picture;
mod prepare;
mod problem;
mod repeat;
mod style;
mod table;
mod tags;
mod text_block;
mod tree;
mod visit;

use std::collections::VecDeque;

use document::Document;
use text::Fonts;

use link::LinkTargets;
use page::layout_section;
use problem::Problems;
use repeat::RepeatedItems;
use text_block::{PageNumbers, TextContext};
use tree::Findings;

pub use error::LayoutError;
pub use geometry::{Rect, Size};
pub use page::Page;
pub use paint::{
    FadedItems, PaintItem, PaintedBookmark, PaintedBorder, PaintedBox, PaintedDashes, PaintedImage,
    PaintedLine, PaintedLink, PaintedRun, PaintedText, Radii, RotatedItems,
};
pub use problem::{ContentProblem, ProblemKind};
pub use tags::{CellNames, ListNumbering, Tag, TagId, TagKind, Tags};

/// Pages that are ready to be drawn, and what did not fit on them.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub pages: Vec<Page>,
    pub tags: Tags,
    pub problems: Vec<ContentProblem>,
}

/// Places the components of a document on pages.
///
/// Content that does not fit is a problem and not an error, so that rendering
/// works with any data.
pub fn layout(document: &Document, fonts: &Fonts) -> Result<Layout, LayoutError> {
    if document.sections.is_empty() {
        return Err(LayoutError::NoSections);
    }
    let mut problems = Problems::default();
    let links = LinkTargets::find(document, &mut problems);
    let context = TextContext {
        fonts,
        style: &document.text_style,
        language: document.metadata.language.as_deref(),
        direction: document.metadata.reading_direction,
        repeated: None,
        links: &links,
        images: &document.images,
        bookmarks: document.bookmarks,
    };
    let mut tags = Tags::default();
    let mut findings = Findings {
        problems: &mut problems,
        tags: &mut tags,
        link_tags: VecDeque::new(),
    };
    let sections = document
        .sections
        .iter()
        .map(|section| layout_section(section, context, &mut findings))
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
            let mut all_items = repeated.on_page(numbers, &mut findings)?;
            all_items.extend(items);
            pages.push(Page {
                size: section.frame.size,
                content: section.frame.content,
                background: section.background,
                items: all_items,
            });
        }
    }
    Ok(Layout {
        pages,
        tags,
        problems: problems.into_vec(),
    })
}
