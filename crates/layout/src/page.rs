use std::ops::RangeInclusive;

use document::{Color, Component, PageSize, Section, pt};

use crate::canvas::{Canvas, TextIds};
use crate::fragment::{Pages, split_over_pages};
use crate::geometry::require_valid_edges;
use crate::problem::{ProblemKind, Problems};
use crate::repeat::repeated_height;
use crate::text_block::TextContext;
use crate::tree::{Block, BlockContent, Room, measure};
use crate::{LayoutError, PaintItem, Rect, Size};

/// Page sides allowed by PDF/A-2, in points.
const PAGE_SIDE_LIMITS: RangeInclusive<f32> = 3.0..=14400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub size: Size,
    /// The area for content inside the page margin and padding.
    pub content: Rect,
    pub background: Option<Color>,
    pub items: Vec<PaintItem>,
}

/// The content of a section before headers and footers are added, because these
/// need to know the number of pages.
pub(crate) struct SectionPages<'a> {
    pub(crate) frame: PageFrame,
    pub(crate) background: Option<Color>,
    pub(crate) header: Option<&'a Component>,
    pub(crate) footer: Option<&'a Component>,
    pub(crate) pages: Vec<Vec<PaintItem>>,
}

/// The areas of a page.
#[derive(Clone, Copy)]
pub(crate) struct PageFrame {
    pub(crate) size: Size,
    pub(crate) content: Rect,
    /// The top and bottom margin without the corners.
    pub(crate) header: Rect,
    pub(crate) footer: Rect,
}

/// Lays out a section on as many pages as its content needs.
pub(crate) fn layout_section<'a>(
    section: &'a Section,
    context: TextContext<'a>,
    text_ids: &mut TextIds,
    problems: &mut Problems,
) -> Result<SectionPages<'a>, LayoutError> {
    let frame = page_frame(section, context, problems)?;
    let mut layers: Vec<(i32, &[Component])> = vec![(0, &section.children)];
    layers.extend(
        section
            .layers
            .iter()
            .map(|layer| (layer.order, layer.children.as_slice())),
    );
    layers.sort_by_key(|&(order, _)| order);

    let mut pages: Vec<Vec<PaintItem>> = vec![Vec::new()];
    for (_, components) in layers {
        let layer = layout_flow(components, &frame, context, text_ids, problems)?;
        if layer.len() > pages.len() {
            pages.resize_with(layer.len(), Vec::new);
        }
        for (page, items) in pages.iter_mut().zip(layer) {
            page.extend(items);
        }
    }
    Ok(SectionPages {
        frame,
        background: section.page.background.and_then(Color::if_visible),
        header: section.header.as_ref(),
        footer: section.footer.as_ref(),
        pages,
    })
}

/// Places components below each other and continues on new pages.
fn layout_flow(
    components: &[Component],
    frame: &PageFrame,
    context: TextContext<'_>,
    text_ids: &mut TextIds,
    problems: &mut Problems,
) -> Result<Vec<Vec<PaintItem>>, LayoutError> {
    let content = frame.content;
    let room = Room {
        width: content.width,
        height: Some(content.height),
    };
    let mut blocks = measure(components, room, context, problems)?.blocks;
    let pages = Pages {
        height: content.height,
    };
    split_over_pages(&mut blocks, pages);
    let room_below = frame.size.height - content.bottom();
    report_past_page_end(&blocks, pages, room_below, problems);
    let mut canvas = Canvas::new(content, text_ids);
    canvas.paint(blocks)?;
    Ok(canvas.into_pages())
}

/// Reports absolute components that do not end on the page where they start.
fn report_past_page_end(
    blocks: &[Block<'_>],
    pages: Pages,
    room_below: f32,
    problems: &mut Problems,
) {
    for block in blocks {
        if block.is_out_of_flow() {
            let page_end = pages.top_of(pages.index_at(block.y) + 1) + room_below;
            let excess = block.bottom().max(block.content.bottom()) - page_end;
            if excess > 0.0 {
                problems.add(block.element, ProblemKind::PastPageEnd { excess });
            }
        }
        if let BlockContent::Children(children) = &block.content {
            report_past_page_end(children, pages, room_below, problems);
        }
    }
}

fn page_frame(
    section: &Section,
    context: TextContext<'_>,
    problems: &mut Problems,
) -> Result<PageFrame, LayoutError> {
    let style = &section.page;
    let size = page_size(style.size)?;
    require_valid_edges("page margin", style.margin)?;
    require_valid_edges("page padding", style.padding)?;

    let width = size.width - (style.margin.left + style.margin.right).points();
    let content_inside = |margin| {
        let content = Rect::covering(size).inset(margin).inset(style.padding);
        (content.width > 0.0 && content.height > 0.0).then_some(content)
    };
    let mut margin = style.margin;
    let mut content = content_inside(margin).ok_or(LayoutError::NoRoomForContent)?;

    for (component, is_header) in [(&section.header, true), (&section.footer, false)] {
        let Some(component) = component else { continue };
        let height = pt(repeated_height(component, width, context, problems)?);
        let mut grown = margin;
        let side = if is_header {
            &mut grown.top
        } else {
            &mut grown.bottom
        };
        if height <= *side {
            continue;
        }
        *side = height;
        if let Some(smaller) = content_inside(grown) {
            (margin, content) = (grown, smaller);
        } else {
            let element = component.box_style().id.as_deref();
            problems.add(element, ProblemKind::CoversContent);
        }
    }
    let (top, bottom) = (margin.top.points(), margin.bottom.points());
    let band = |y, height| Rect {
        x: style.margin.left.points(),
        y,
        width,
        height,
    };
    Ok(PageFrame {
        size,
        content,
        header: band(0.0, top),
        footer: band(size.height - bottom, bottom),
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
