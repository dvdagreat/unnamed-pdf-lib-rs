use std::ops::RangeInclusive;

use document::{Color, PageSize, PageStyle, Section};

use crate::geometry::require_valid_edges;
use crate::{LayoutError, Rect, Size};

/// Page sides allowed by PDF/A-2, in points.
const PAGE_SIDE_LIMITS: RangeInclusive<f32> = 3.0..=14400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub size: Size,
    /// The area left for content inside the page margin and padding.
    pub content: Rect,
    pub background: Option<Color>,
}

pub(crate) fn layout_section(section: &Section) -> Result<Page, LayoutError> {
    let size = page_size(section.page.size)?;
    Ok(Page {
        size,
        content: content_area(size, &section.page)?,
        background: section
            .page
            .background
            .filter(|color| !color.is_invisible()),
    })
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
