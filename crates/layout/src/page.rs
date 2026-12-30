use std::ops::RangeInclusive;

use document::{Color, Component, PageSize, Section, pt};

use crate::canvas::Canvas;
use crate::fragment::split_over_pages;
use crate::geometry::require_valid_edges;
use crate::numbering::PageStarts;
use crate::pages::Pages;
use crate::problem::{ProblemKind, Problems};
use crate::repeat::repeated_height;
use crate::text_block::TextContext;
use crate::tree::{Block, Findings, Room, measure};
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
    pub(crate) starts: PageStarts,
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
    context: TextContext<'_>,
    findings: &mut Findings<'_>,
) -> Result<SectionPages<'a>, LayoutError> {
    let frame = page_frame(section, context, findings)?;
    let mut layers: Vec<(i32, &[Component])> = vec![(0, &section.children)];
    layers.extend(
        section
            .layers
            .iter()
            .map(|layer| (layer.order, layer.children.as_slice())),
    );
    layers.sort_by_key(|&(order, _)| order);

    let mut starts = PageStarts::default();
    starts.add_repeated(section.header.iter().chain(&section.footer), context.links);
    let mut pages: Vec<Vec<PaintItem>> = vec![Vec::new()];
    for (_, components) in layers {
        let (layer, starts_in_layer) = layout_flow(components, &frame, context, findings)?;
        starts.merge(starts_in_layer);
        if layer.len() > pages.len() {
            pages.resize_with(layer.len(), Vec::new);
        }
        for (page, items) in pages.iter_mut().zip(layer) {
            page.extend(items);
        }
    }
    starts.limit_to(pages.len());
    Ok(SectionPages {
        frame,
        background: section.page.background.and_then(Color::if_visible),
        header: section.header.as_ref(),
        footer: section.footer.as_ref(),
        pages,
        starts,
    })
}

/// The part of the designed content height that a growing header and footer have
/// to leave. With less room, a document would need a huge number of pages.
const SMALLEST_CONTENT: f32 = 0.25;

/// Places components below each other and continues on new pages.
fn layout_flow(
    components: &[Component],
    frame: &PageFrame,
    context: TextContext<'_>,
    findings: &mut Findings<'_>,
) -> Result<(Vec<Vec<PaintItem>>, PageStarts), LayoutError> {
    let content = frame.content;
    let room = Room {
        width: content.width,
        height: Some(content.height),
    };
    let mut blocks = measure(components, room, context, findings)?.blocks;
    let pages = Pages::new(content.height);
    split_over_pages(&mut blocks, pages);
    let room_below = frame.size.height - content.bottom();
    report_past_page_end(&blocks, pages, room_below, findings.problems);
    let mut canvas = Canvas::new(content, room_below, context.links);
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
            let page = pages
                .home_of(block)
                .unwrap_or_else(|| pages.index_at(block.y));
            let page_end = pages.top_of(page + 1) + room_below;
            let excess = block.bottom().max(block.content.bottom()) - page_end;
            if excess > 0.0 {
                problems.add(block.element, ProblemKind::PastPageEnd { excess });
            }
        }
        for group in block.content.groups() {
            report_past_page_end(group, pages, room_below, problems);
        }
    }
}

fn page_frame(
    section: &Section,
    context: TextContext<'_>,
    findings: &mut Findings<'_>,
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
    let least_height = content.height * SMALLEST_CONTENT;

    for (component, is_header) in [(&section.header, true), (&section.footer, false)] {
        let Some(component) = component else { continue };
        let height = pt(repeated_height(component, width, context, findings)?);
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
        let smaller = content_inside(grown).filter(|smaller| smaller.height >= least_height);
        if let Some(smaller) = smaller {
            (margin, content) = (grown, smaller);
        } else {
            let element = component.box_style().id.as_deref();
            findings.problems.add(element, ProblemKind::CoversContent);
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
