//! Turns placed blocks into drawing instructions for each page.

use document::{Border, BoxStyle, Color, TableLines};

use crate::fragment::Pages;
use crate::paint::{PaintItem, PaintedBorder, PaintedBox, PaintedImage, Radii};
use crate::picture::PlacedPicture;
use crate::text_block::PlacedLine;
use crate::tree::{Block, BlockContent, TableRow, TableRows, TextLines};
use crate::{LayoutError, Rect};

const PAGE_LIMIT: usize = 100_000;

/// Pages that grow in number as blocks are painted on them.
pub(crate) struct Canvas {
    pages: Pages,
    /// Where the content starts on each page.
    content: Rect,
    items: Vec<Vec<PaintItem>>,
}

/// How to paint blocks that may appear more than once.
#[derive(Clone, Copy, Default)]
struct Copying {
    shift: f32,
    /// Screen readers read only the original.
    is_copy: bool,
}

impl Canvas {
    pub(crate) fn new(content: Rect) -> Self {
        Self {
            pages: Pages {
                height: content.height,
            },
            content,
            items: vec![Vec::new()],
        }
    }

    /// A canvas for components that do not continue on other pages.
    pub(crate) fn single(origin: Rect) -> Self {
        Self {
            pages: Pages { height: f32::MAX },
            ..Self::new(origin)
        }
    }

    pub(crate) fn into_items(self) -> Vec<PaintItem> {
        self.items.into_iter().flatten().collect()
    }

    pub(crate) fn into_pages(self) -> Vec<Vec<PaintItem>> {
        self.items
    }

    pub(crate) fn paint(&mut self, blocks: &[Block<'_>]) -> Result<(), LayoutError> {
        self.paint_blocks(blocks, Copying::default())
    }

    fn paint_blocks(&mut self, blocks: &[Block<'_>], copying: Copying) -> Result<(), LayoutError> {
        for block in blocks {
            let rect = self.on_canvas(block.x, block.y + copying.shift, block.width, block.height);
            if let Some(painted) = visible_box(block.style, rect) {
                self.paint_box(&painted)?;
            }
            match &block.content {
                BlockContent::Children(children) => self.paint_blocks(children, copying)?,
                BlockContent::Text(text) => self.paint_text(text, copying)?,
                BlockContent::Table(table) => self.paint_table(table, copying)?,
                BlockContent::Picture(picture) => self.paint_picture(picture, copying)?,
            }
        }
        Ok(())
    }

    /// `x` becomes a position on the page. `y` stays on the endless page.
    fn on_canvas(&self, x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x: x + self.content.x,
            y,
            width,
            height,
        }
    }

    fn paint_table(&mut self, table: &TableRows<'_>, copying: Copying) -> Result<(), LayoutError> {
        let (header, body) = table.rows.split_at(table.header_count);
        let Some(first) = table.rows.first() else {
            return Ok(());
        };
        self.paint_rows(table, header, copying)?;
        for top in &table.header_copies {
            let copy = Copying {
                shift: top - first.top + copying.shift,
                is_copy: true,
            };
            self.paint_rows(table, header, copy)?;
        }
        self.paint_rows(table, body, copying)
    }

    fn paint_rows(
        &mut self,
        table: &TableRows<'_>,
        rows: &[TableRow<'_>],
        copying: Copying,
    ) -> Result<(), LayoutError> {
        for row in rows {
            if let Some(color) = row.background.and_then(Color::if_visible) {
                let rect =
                    self.on_canvas(table.x, row.top + copying.shift, table.width, row.height);
                self.paint_box(&filled(rect, color))?;
            }
            self.paint_blocks(&row.cells, copying)?;
            if let Some(lines) = &table.lines {
                self.paint_cell_lines(table, row, lines, copying)?;
            }
        }
        Ok(())
    }

    /// Draws the lines above and to the left of each cell, except at the edges of the table.
    fn paint_cell_lines(
        &mut self,
        table: &TableRows<'_>,
        row: &TableRow<'_>,
        lines: &TableLines,
        copying: Copying,
    ) -> Result<(), LayoutError> {
        const TOLERANCE: f32 = 0.01;

        let width = lines.width.points();
        let Some(color) = lines.color.if_visible().filter(|_| width > 0.0) else {
            return Ok(());
        };
        let table_top = table.rows.first().map_or(0.0, |first| first.top);
        for cell in &row.cells {
            let top = cell.y + copying.shift;
            if lines.between_rows && cell.y > table_top + TOLERANCE {
                let line = self.on_canvas(cell.x, top - width / 2.0, cell.width, width);
                self.paint_box(&filled(line, color))?;
            }
            if lines.between_columns && cell.x > table.x + TOLERANCE {
                let line = self.on_canvas(cell.x - width / 2.0, top, width, cell.height);
                self.paint_box(&filled(line, color))?;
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

    fn paint_box(&mut self, painted: &PaintedBox) -> Result<(), LayoutError> {
        let first = self.pages.index_at(painted.rect.y);
        let last = self
            .pages
            .last_index_before(painted.rect.bottom())
            .max(first);
        for page in first..=last {
            let part = self.part_on_page(painted, page, first == last);
            self.add(page, PaintItem::Box(part))?;
        }
        Ok(())
    }

    fn paint_picture(
        &mut self,
        picture: &PlacedPicture<'_>,
        copying: Copying,
    ) -> Result<(), LayoutError> {
        let mut painted = picture.paint();
        if copying.is_copy {
            painted.tag = None;
        }
        let area = picture.area;
        if area.width <= 0.0 || area.height <= 0.0 {
            return Ok(());
        }
        let top = area.y + copying.shift;
        let first = self.pages.index_at(top);
        let last = self.pages.last_index_before(top + area.height).max(first);
        for page in first..=last {
            let on_page = |rect: Rect| Rect {
                x: rect.x + self.content.x,
                y: self.local_y(rect.y + copying.shift, page),
                ..rect
            };
            let part = PaintedImage {
                rect: on_page(painted.rect),
                shape: painted.shape.map(|(area, radii)| (on_page(area), radii)),
                visible: (first != last).then_some(self.content),
                ..painted.clone()
            };
            self.add(page, PaintItem::Image(part))?;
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

    fn paint_text(&mut self, text: &TextLines<'_>, copying: Copying) -> Result<(), LayoutError> {
        let mut lines = text
            .lines
            .iter()
            .zip(text.tops.iter().map(|top| top + copying.shift))
            .peekable();
        while let Some(&(_, top)) = lines.peek() {
            let page = self.pages.index_at(top);
            let mut on_page = Vec::new();
            while let Some((line, top)) =
                lines.next_if(|&(_, top)| self.pages.index_at(top) == page)
            {
                on_page.push(PlacedLine {
                    line: line.clone(),
                    x: text.x + self.content.x,
                    top: self.local_y(top, page),
                });
            }
            let mut painted = text.text.paint(on_page, text.width);
            if copying.is_copy {
                painted.tag = None;
            }
            if !painted.runs.is_empty() {
                self.add(page, PaintItem::Text(painted))?;
            }
        }
        Ok(())
    }
}

fn filled(rect: Rect, color: Color) -> PaintedBox {
    PaintedBox {
        rect,
        visible: None,
        radii: Radii::default(),
        background: Some(color),
        border: None,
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
        radii: Radii::of(style.radius).fitted_to(rect),
        background,
        border,
    })
}

fn painted_border(border: Border) -> Option<PaintedBorder> {
    let color = border.color.if_visible()?;
    let width = border.width.points();
    (width > 0.0).then_some(PaintedBorder { width, color })
}
