use std::ops::RangeInclusive;

use document::{Color, PageSize, PageStyle, Section};

use crate::canvas::{Canvas, TextIds};
use crate::fragment::{Pages, split_over_pages};
use crate::geometry::require_valid_edges;
use crate::text_block::TextContext;
use crate::tree::{Room, measure};
use crate::{LayoutError, PaintItem, Rect, Size};

/// Page sides allowed by PDF/A-2, in points.
const PAGE_SIDE_LIMITS: RangeInclusive<f32> = 3.0..=14400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub size: Size,
    /// The area left for content inside the page margin and padding.
    pub content: Rect,
    pub background: Option<Color>,
    pub items: Vec<PaintItem>,
}

/// Lays out a section on as many pages as its content needs.
pub(crate) fn layout_section(
    section: &Section,
    context: TextContext<'_>,
    text_ids: &mut TextIds,
) -> Result<Vec<Page>, LayoutError> {
    let size = page_size(section.page.size)?;
    let content = content_area(size, &section.page)?;
    let room = Room {
        width: content.width,
        height: Some(content.height),
    };
    let mut blocks = measure(&section.children, room, context)?;
    split_over_pages(
        &mut blocks,
        Pages {
            height: content.height,
        },
    );
    let mut canvas = Canvas::new(content, text_ids);
    canvas.paint(blocks)?;

    let background = section.page.background.and_then(Color::if_visible);
    Ok(canvas
        .into_pages()
        .into_iter()
        .map(|items| Page {
            size,
            content,
            background,
            items,
        })
        .collect())
}

fn page_size(size: PageSize) -> Result<Size, LayoutError> {
    let (width, height) = (size.width.points(), size.height.points());
    if PAGE_SIDE_LIMITS.contains(&width) && PAGE_SIDE_LIMITS.contains(&height) {
        Ok(Size { width, height })
    } else {
        Err(LayoutError::PageSizeOutOfRange { width, height })
    }
}

fn content_area(size: Size, style: &PageStyle) -> Result<Rect, LayoutError> {
    require_valid_edges("page margin", style.margin)?;
    require_valid_edges("page padding", style.padding)?;

    let content = Rect::covering(size)
        .inset(style.margin)
        .inset(style.padding);
    if content.width > 0.0 && content.height > 0.0 {
        Ok(content)
    } else {
        Err(LayoutError::NoRoomForContent)
    }
}
