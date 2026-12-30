//! Turns placed blocks into drawing instructions for each page.

use document::{Border, BoxStyle, Color, Divider, LinePattern, TableLines};

use crate::divider;
use crate::fragment::translate;
use crate::link::LinkTargets;
use crate::list::Marker;
use crate::numbering::PageStarts;
use crate::pages::{PAGE_LIMIT, Pages, TOLERANCE};
use crate::paint::{
    FadedItems, PaintItem, PaintedBorder, PaintedBox, PaintedImage, PaintedLink, Radii,
};
use crate::picture::PlacedPicture;
use crate::text_block::PlacedLine;
use crate::tree::{Block, BlockContent, TableRow, TableRows, TextLines};
use crate::{LayoutError, Rect};

/// Pages that grow in number as blocks are painted on them.
pub(crate) struct Canvas<'l> {
    links: &'l LinkTargets<'l>,
    pages: Pages,
    /// Where the content starts on each page.
    content: Rect,
    /// The height of the page below the content.
    room_below: f32,
    /// The page that an absolute component stays on.
    fixed_page: Option<usize>,
    items: Vec<Vec<PaintItem>>,
    /// The first page with a visible part of the component that is being painted.
    first_visible: Option<usize>,
    starts: PageStarts,
}

impl<'l> Canvas<'l> {
    pub(crate) fn new(content: Rect, room_below: f32, links: &'l LinkTargets<'l>) -> Self {
        Self {
            links,
            pages: Pages::new(content.height),
            content,
            room_below,
            fixed_page: None,
            items: vec![Vec::new()],
            first_visible: None,
            starts: PageStarts::default(),
        }
    }

    /// A canvas for components that do not continue on other pages.
    pub(crate) fn single(origin: Rect, links: &'l LinkTargets<'l>) -> Self {
        Self {
            pages: Pages::endless(),
            ..Self::new(origin, 0.0, links)
        }
    }

    pub(crate) fn into_items(self) -> Vec<PaintItem> {
        self.items.into_iter().flatten().collect()
    }

    /// Returns the pages and where components start on them.
    pub(crate) fn into_pages(self) -> (Vec<Vec<PaintItem>>, PageStarts) {
        (self.items, self.starts)
    }

    /// Paints blocks and frees their memory along the way.
    pub(crate) fn paint(&mut self, blocks: Vec<Block<'_>>) -> Result<(), LayoutError> {
        for block in blocks {
            let surrounding_page = self.fixed_page;
            let is_out_of_flow = block.is_out_of_flow();
            let first_visible = self.first_visible;
            self.fixed_page = surrounding_page.or_else(|| self.only_page_of(&block));
            let opacity = block.style.opacity;
            if opacity < 1.0 {
                let counts: Vec<usize> = self.items.iter().map(Vec::len).collect();
                self.paint_block(block)?;
                self.fade(opacity, &counts);
            } else {
                self.paint_block(block)?;
            }
            self.fixed_page = surrounding_page;
            if is_out_of_flow {
                self.first_visible = first_visible;
            }
        }
        Ok(())
    }

    /// Finds the page that shows all of an absolute component, margins included.
    fn only_page_of(&self, block: &Block<'_>) -> Option<usize> {
        let page = self.pages.home_of(block)?;
        let end = self.pages.top_of(page + 1) + self.room_below;
        let bottom = block.bottom().max(block.content.bottom());
        (bottom <= end + TOLERANCE).then_some(page)
    }

    fn page_at(&self, y: f32) -> usize {
        self.fixed_page.unwrap_or_else(|| self.pages.index_at(y))
    }

    /// The page that holds the last part of something that ends at `bottom`.
    fn last_page_before(&self, bottom: f32) -> usize {
        self.fixed_page
            .unwrap_or_else(|| self.pages.last_index_before(bottom))
    }

    /// Paints a block and finds out on which page it starts, if text shows that.
    fn paint_block(&mut self, block: Block<'_>) -> Result<(), LayoutError> {
        let id = block.style.id.as_deref();
        let Some(id) = id.filter(|id| self.links.is_numbered(id)) else {
            return self.paint_parts(block);
        };
        let place = self.on_canvas(block.x, block.y, block.width, block.height);
        let first_visible = self.first_visible.take();
        self.paint_parts(block)?;
        let measured_page = self.page_at(place.y);
        let start = self.first_visible.unwrap_or(measured_page);
        self.starts.add(id, start);
        self.first_visible = first_visible.into_iter().chain(self.first_visible).min();
        if self.links.is_linked(id) {
            // A click leads to the page that the text names, even if the box
            // starts with empty space on the page before.
            let y = if start == measured_page {
                self.local_y(place.y, start)
            } else {
                self.content.y
            };
            self.add_link_target(id, start, place.x, y)?;
        }
        Ok(())
    }

    fn paint_parts(&mut self, mut block: Block<'_>) -> Result<(), LayoutError> {
        let rect = self.on_canvas(block.x, block.y, block.width, block.height);
        if let Some(painted) = visible_box(block.style, rect) {
            self.paint_box(&painted)?;
        }
        self.paint_link(&block)?;
        for marker in std::mem::take(&mut block.markers) {
            let (top, baseline) = block
                .first_line()
                .unwrap_or((block.y, block.y + marker.ascent()));
            self.paint_marker(marker, top, baseline)?;
        }
        match block.content {
            BlockContent::Children(children) => self.paint(children),
            BlockContent::Text(text) => self.paint_text(*text),
            BlockContent::Table(table) => self.paint_table(*table),
            BlockContent::Picture(picture) => self.paint_picture(&picture),
            BlockContent::Divider(divider) => self.paint_divider(divider, rect),
        }
    }

    /// Fades what was painted on each page since it had the given number of items.
    fn fade(&mut self, opacity: f32, counts: &[usize]) {
        let counts = counts.iter().copied().chain(std::iter::repeat(0));
        for (page, count) in self.items.iter_mut().zip(counts) {
            if page.len() > count {
                let items = page.split_off(count);
                page.push(PaintItem::Faded(FadedItems { opacity, items }));
            }
        }
    }

    /// The part of a rectangle on each page, in the coordinates of the page.
    fn parts_of(&self, rect: Rect) -> Vec<(usize, Rect)> {
        let first = self.page_at(rect.y);
        let last = self.last_page_before(rect.bottom()).max(first);
        if first == last {
            let y = self.local_y(rect.y, first);
            return vec![(first, Rect { y, ..rect })];
        }
        let part = |page| {
            let top = rect.y.max(self.pages.top_of(page));
            let bottom = rect.bottom().min(self.pages.top_of(page + 1));
            Rect {
                y: self.local_y(top, page),
                height: bottom - top,
                ..rect
            }
        };
        (first..=last)
            .map(|page| (page, part(page)))
            .filter(|(_, part)| part.height > 0.0)
            .collect()
    }

    /// Marks where links lead and where a click on the block leads.
    fn paint_link(&mut self, block: &Block<'_>) -> Result<(), LayoutError> {
        let rect = self.on_canvas(block.x, block.y, block.width, block.height);
        if let Some(id) = &block.style.id
            && self.links.is_linked(id)
            && !self.links.is_numbered(id)
        {
            let page = self.page_at(rect.y);
            self.add_link_target(id, page, rect.x, self.local_y(rect.y, page))?;
        }
        let (Some(tag), Some(target)) = (block.link, &block.style.link) else {
            return Ok(());
        };
        for (page, visible) in self.parts_of(rect) {
            let link = PaintedLink {
                rect: visible,
                target: (**target).clone(),
                description: target.to_string(),
                tag,
            };
            self.add(page, PaintItem::Link(link))?;
        }
        Ok(())
    }

    fn add_link_target(
        &mut self,
        id: &str,
        page: usize,
        x: f32,
        y: f32,
    ) -> Result<(), LayoutError> {
        let id = id.to_owned();
        self.add(page, PaintItem::LinkTarget { id, x, y })
    }

    /// `top` is where the line of the marker starts.
    fn paint_marker(&mut self, marker: Marker, top: f32, baseline: f32) -> Result<(), LayoutError> {
        let page = self.page_at(top);
        let baseline = self.local_y(baseline, page);
        self.add(page, marker.paint(self.content.x, baseline))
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

    fn paint_table(&mut self, mut table: TableRows<'_>) -> Result<(), LayoutError> {
        let Some(top) = table.rows.first().map(|first| first.top) else {
            return Ok(());
        };
        let body = table.rows.split_off(table.header_count);
        let frame = TableFrame {
            x: table.x,
            top,
            lines: table.lines,
        };
        let copies: Vec<Vec<TableRow>> = table
            .header_copies
            .iter()
            .map(|copy_top| copy_rows(&table.rows, copy_top - top))
            .collect();
        self.paint_rows(&frame, table.rows)?;
        for (copy, &top) in copies.into_iter().zip(&table.header_copies) {
            self.paint_rows(&TableFrame { top, ..frame }, copy)?;
        }
        self.paint_rows(&frame, body)
    }

    fn paint_rows(
        &mut self,
        table: &TableFrame,
        rows: Vec<TableRow<'_>>,
    ) -> Result<(), LayoutError> {
        for row in rows {
            if let Some(color) = row.background.and_then(Color::if_visible) {
                for rect in areas_of_cells(&row.cells) {
                    let rect = self.on_canvas(rect.x, rect.y, rect.width, rect.height);
                    self.paint_box(&filled(rect, color))?;
                }
            }
            let lines: Vec<PaintedBox> = table
                .lines
                .iter()
                .flat_map(|lines| self.cell_lines(table, &row, lines))
                .collect();
            self.paint(row.cells)?;
            for line in &lines {
                self.paint_box(line)?;
            }
        }
        Ok(())
    }

    /// The lines above and to the left of each cell, except at the edges of the table.
    fn cell_lines(
        &self,
        table: &TableFrame,
        row: &TableRow<'_>,
        lines: &TableLines,
    ) -> Vec<PaintedBox> {
        const TOLERANCE: f32 = 0.01;

        let width = lines.width.points();
        let Some(color) = lines.color.if_visible().filter(|_| width > 0.0) else {
            return Vec::new();
        };
        let mut painted = Vec::new();
        for cell in &row.cells {
            if lines.between_rows && cell.y > table.top + TOLERANCE {
                let line = self.on_canvas(cell.x, cell.y - width / 2.0, cell.width, width);
                painted.push(filled(line, color));
            }
            if lines.between_columns && cell.x > table.x + TOLERANCE {
                let line = self.on_canvas(cell.x - width / 2.0, cell.y, width, cell.height);
                painted.push(filled(line, color));
            }
        }
        painted
    }

    fn add(&mut self, page: usize, item: PaintItem) -> Result<(), LayoutError> {
        if page >= PAGE_LIMIT {
            return Err(LayoutError::TooManyPages { limit: PAGE_LIMIT });
        }
        if page >= self.items.len() {
            self.items.resize_with(page + 1, Vec::new);
        }
        if is_visible(&item) {
            self.first_visible = Some(self.first_visible.map_or(page, |first| first.min(page)));
        }
        self.items[page].push(item);
        Ok(())
    }

    /// Converts a height on the endless page to one on the given page.
    fn local_y(&self, y: f32, page: usize) -> f32 {
        y - self.pages.top_of(page) + self.content.y
    }

    fn paint_box(&mut self, painted: &PaintedBox) -> Result<(), LayoutError> {
        let first = self.page_at(painted.rect.y);
        let last = self.last_page_before(painted.rect.bottom()).max(first);
        for page in first..=last {
            let part = self.part_on_page(painted, page, first == last);
            self.add(page, PaintItem::Box(part))?;
        }
        Ok(())
    }

    fn paint_picture(&mut self, picture: &PlacedPicture<'_>) -> Result<(), LayoutError> {
        let Some(painted) = picture.paint() else {
            return Ok(());
        };
        let area = picture.area;
        if area.width <= 0.0 || area.height <= 0.0 {
            return Ok(());
        }
        let first = self.page_at(area.y);
        let last = self.last_page_before(area.bottom()).max(first);
        for page in first..=last {
            let on_page = |rect: Rect| Rect {
                x: rect.x + self.content.x,
                y: self.local_y(rect.y, page),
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

    /// Edges that lie on other pages move out of sight, so that borders and
    /// corners stay open where the box continues.
    fn part_on_page(&self, painted: &PaintedBox, page: usize, is_whole: bool) -> PaintedBox {
        // A border right at the end of the page would shine through a little.
        const SPARE: f32 = 1.0;

        let y = self.local_y(painted.rect.y, page);
        if is_whole {
            return PaintedBox {
                rect: Rect { y, ..painted.rect },
                ..*painted
            };
        }

        let border = painted.border.map_or(0.0, |border| border.width);
        let hidden = border + painted.radii.largest() + SPARE;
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

    fn paint_divider(&mut self, divider: &Divider, rect: Rect) -> Result<(), LayoutError> {
        let line = divider::line_in(divider, rect);
        let Some(color) = divider.color.if_visible() else {
            return Ok(());
        };
        if line.width <= 0.0 || line.height <= 0.0 {
            return Ok(());
        }
        if divider.pattern == LinePattern::Solid {
            return self.paint_box(&filled(line, color));
        }
        for (page, part) in self.parts_of(line) {
            if let Some(dashes) = divider::dashes(divider, part) {
                self.add(page, PaintItem::Dashes(dashes))?;
            }
        }
        Ok(())
    }

    fn paint_text(&mut self, text: TextLines) -> Result<(), LayoutError> {
        if let Some(&top) = text.tops.first() {
            let page = self.page_at(top);
            if let Some(bookmark) = text.looks.bookmark_at(self.local_y(top, page)) {
                self.add(page, PaintItem::Bookmark(bookmark))?;
            }
        }
        let mut lines = text.lines.into_iter().zip(text.tops).peekable();
        while let Some(&(_, top)) = lines.peek() {
            let page = self.page_at(top);
            let mut on_page = Vec::with_capacity(1);
            while let Some((line, top)) = lines.next_if(|&(_, top)| self.page_at(top) == page) {
                on_page.push(PlacedLine {
                    line,
                    x: text.x + self.content.x,
                    top: self.local_y(top, page),
                });
            }
            let painted = text.looks.paint(on_page, text.width);
            if !painted.runs.is_empty() {
                self.add(page, PaintItem::Text(painted))?;
            }
        }
        Ok(())
    }
}

/// What the rows of a table have in common.
#[derive(Clone, Copy)]
struct TableFrame {
    x: f32,
    top: f32,
    lines: Option<TableLines>,
}

/// Header rows for another page. Screen readers read only the original.
/// The areas behind the cells of a row. Neighbors of the same height share one.
/// A cell that reaches into other rows has an area of its own.
fn areas_of_cells(cells: &[Block<'_>]) -> Vec<Rect> {
    let mut areas: Vec<Rect> = Vec::new();
    for cell in cells {
        let area = Rect {
            x: cell.x,
            y: cell.y,
            width: cell.width,
            height: cell.height,
        };
        match areas.last_mut() {
            Some(last) if last.is_beside(area) => last.width = area.right() - last.x,
            Some(last) if area.is_beside(*last) => {
                last.width = last.right() - area.x;
                last.x = area.x;
            }
            _ => areas.push(area),
        }
    }
    areas
}

fn copy_rows<'a>(rows: &[TableRow<'a>], shift: f32) -> Vec<TableRow<'a>> {
    let mut copy = rows.to_vec();
    for row in &mut copy {
        translate(&mut row.cells, shift);
        remove_tags(&mut row.cells);
    }
    copy
}

fn remove_tags(blocks: &mut [Block<'_>]) {
    for block in blocks {
        block.link = None;
        block.markers.iter_mut().for_each(Marker::remove_tag);
        match &mut block.content {
            BlockContent::Text(text) => text.looks.remove_tags(),
            BlockContent::Picture(picture) => picture.prepared.tag = None,
            BlockContent::Children(_) | BlockContent::Divider(_) | BlockContent::Table(_) => {}
        }
        for group in block.content.groups_mut() {
            remove_tags(group);
        }
    }
}

fn is_visible(item: &PaintItem) -> bool {
    !matches!(
        item,
        PaintItem::Link(_) | PaintItem::LinkTarget { .. } | PaintItem::Bookmark(_)
    )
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
