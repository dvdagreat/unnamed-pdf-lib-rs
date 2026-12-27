//! Turns placed blocks into drawing instructions for each page.

use document::{Border, BoxStyle, Color, Corners};

use crate::fragment::Pages;
use crate::paint::{PaintItem, PaintedBorder, PaintedBox, Radii};
use crate::text_block::PlacedLine;
use crate::tree::{Block, BlockContent, TextLines};
use crate::{LayoutError, Rect};

const PAGE_LIMIT: usize = 100_000;

/// Numbers the texts of a document, so that parts of the same text can be linked.
#[derive(Default)]
pub(crate) struct TextIds(usize);

impl TextIds {
    fn next(&mut self) -> usize {
        self.0 += 1;
        self.0
    }
}

/// Pages that grow in number as blocks are painted on them.
pub(crate) struct Canvas<'a> {
    pages: Pages,
    /// Where the content starts on each page.
    content: Rect,
    items: Vec<Vec<PaintItem>>,
    text_ids: &'a mut TextIds,
}

impl<'a> Canvas<'a> {
    pub(crate) fn new(content: Rect, text_ids: &'a mut TextIds) -> Self {
        Self {
            pages: Pages {
                height: content.height,
            },
            content,
            items: vec![Vec::new()],
            text_ids,
        }
    }

    /// A canvas for components that do not continue on other pages.
    pub(crate) fn single(origin: Rect, text_ids: &'a mut TextIds) -> Self {
        Self {
            pages: Pages { height: f32::MAX },
            ..Self::new(origin, text_ids)
        }
    }

    pub(crate) fn into_items(self) -> Vec<PaintItem> {
        self.items.into_iter().flatten().collect()
    }

    pub(crate) fn into_pages(self) -> Vec<Vec<PaintItem>> {
        self.items
    }

    pub(crate) fn paint(&mut self, blocks: Vec<Block<'_>>) -> Result<(), LayoutError> {
        for block in blocks {
            self.paint_box(&block)?;
            match block.content {
                BlockContent::Children(children) => self.paint(children)?,
                BlockContent::Text(text) => self.paint_text(*text)?,
            }
        }
        Ok(())
    }

    fn add(&mut self, page: usize, item: PaintItem) -> Result<(), LayoutError> {
        if page >= PAGE_LIMIT {
            return Err(LayoutError::TooManyPages { limit: PAGE_LIMIT });
        }
        if page >= self.items.len() {
            self.items.resize_with(page + 1, Vec::new);
        }
        self.items[page].push(item);
        Ok(())
    }

    /// Converts a height on the endless page to one on the given page.
    fn local_y(&self, y: f32, page: usize) -> f32 {
        y - self.pages.top_of(page) + self.content.y
    }

    fn paint_box(&mut self, block: &Block<'_>) -> Result<(), LayoutError> {
        let rect = Rect {
            x: block.x + self.content.x,
            y: block.y,
            width: block.width,
            height: block.height,
        };
        let Some(painted) = visible_box(block.style, rect) else {
            return Ok(());
        };
        let first = self.pages.index_at(rect.y);
        let last = self.pages.last_index_before(rect.bottom()).max(first);
        for page in first..=last {
            let part = self.part_on_page(&painted, page, first == last);
            self.add(page, PaintItem::Box(part))?;
        }
        Ok(())
    }

    /// Edges that lie on other pages move just out of sight, so that borders and
    /// corners stay open where the box continues.
    fn part_on_page(&self, painted: &PaintedBox, page: usize, is_whole: bool) -> PaintedBox {
        let y = self.local_y(painted.rect.y, page);
        if is_whole {
            return PaintedBox {
                rect: Rect { y, ..painted.rect },
                ..*painted
            };
        }

        let border = painted.border.map_or(0.0, |border| border.width);
        let hidden = border + painted.radii.largest();
        let page_top = self.content.y;
        let page_bottom = self.content.bottom();
        let top = y.max(page_top - hidden);
        let bottom = (y + painted.rect.height).min(page_bottom + hidden);
        let visible_top = top.max(page_top);
        PaintedBox {
            rect: Rect {
                y: top,
                height: bottom - top,
                ..painted.rect
            },
            visible: Some(Rect {
                y: visible_top,
                height: bottom.min(page_bottom) - visible_top,
                ..painted.rect
            }),
            ..*painted
        }
    }

    fn paint_text(&mut self, text: TextLines<'_>) -> Result<(), LayoutError> {
        let id = self.text_ids.next();
        let mut lines = text.lines.into_iter().zip(text.tops).peekable();
        while let Some(&(_, top)) = lines.peek() {
            let page = self.pages.index_at(top);
            let mut on_page = Vec::new();
            while let Some((line, top)) =
                lines.next_if(|&(_, top)| self.pages.index_at(top) == page)
            {
                on_page.push(PlacedLine {
                    line,
                    x: text.x + self.content.x,
                    top: self.local_y(top, page),
                });
            }
            let painted = text.text.paint(id, on_page, text.width);
            if !painted.runs.is_empty() {
                self.add(page, PaintItem::Text(painted))?;
            }
        }
        Ok(())
    }
}

/// Returns nothing when the box has no visible part.
fn visible_box(style: &BoxStyle, rect: Rect) -> Option<PaintedBox> {
    let background = style.background.and_then(Color::if_visible);
    let border = style.border.and_then(painted_border);
    let has_area = rect.width > 0.0 && rect.height > 0.0;

    (has_area && (background.is_some() || border.is_some())).then(|| PaintedBox {
        rect,
        visible: None,
        radii: radii(style.radius).fitted_to(rect),
        background,
        border,
    })
}

fn painted_border(border: Border) -> Option<PaintedBorder> {
    let color = border.color.if_visible()?;
    let width = border.width.points();
    (width > 0.0).then_some(PaintedBorder { width, color })
}

fn radii(corners: Corners) -> Radii {
    Radii {
        top_left: corners.top_left.points(),
        top_right: corners.top_right.points(),
        bottom_right: corners.bottom_right.points(),
        bottom_left: corners.bottom_left.points(),
    }
}
