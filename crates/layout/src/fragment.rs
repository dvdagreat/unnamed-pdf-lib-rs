//! Splits an endless page into real ones.
//!
//! Content that would cross the end of a page moves down to the next one, and
//! everything below it moves along.

use std::ops::Range;

use document::{Dimension, Position};
use text::Line;

use crate::list::Marker;
use crate::tree::{Block, BlockContent, TableRow, TableRows, TextLines};

/// Differences below this many points are rounding noise.
const TOLERANCE: f32 = 0.01;

pub(crate) const PAGE_LIMIT: usize = 100_000;

/// A page never ends or starts with a single line of a longer paragraph.
const MIN_LINES_TOGETHER: usize = 2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pages {
    height: f32,
    /// Where the first component starts. Nothing is above it on the first page.
    start: f32,
}

impl Pages {
    pub(crate) const fn new(height: f32) -> Self {
        Self { height, start: 0.0 }
    }

    pub(crate) const fn endless() -> Self {
        Self::new(f32::MAX)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn index_at(self, y: f32) -> usize {
        let index = ((y + TOLERANCE) / self.height).max(0.0) as usize;
        index.min(PAGE_LIMIT)
    }

    /// The page that holds the last part of something that ends at `bottom`.
    pub(crate) fn last_index_before(self, bottom: f32) -> usize {
        self.index_at(bottom - 2.0 * TOLERANCE)
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn top_of(self, index: usize) -> f32 {
        index as f32 * self.height
    }

    fn next_top(self, y: f32) -> f32 {
        // Past the last possible page, nothing moves back up.
        self.top_of(self.index_at(y) + 1).max(y)
    }

    fn is_top(self, y: f32) -> bool {
        y <= self.start + TOLERANCE || (y - self.top_of(self.index_at(y))).abs() <= TOLERANCE
    }

    fn fits(self, y: f32, height: f32) -> bool {
        y + height <= self.next_top(y) + TOLERANCE
    }

    fn can_hold(self, height: f32) -> bool {
        height <= self.height + TOLERANCE
    }

    /// Heights of more than a page do not count, because no other place is better for them.
    fn tallest_that_fits(self, heights: impl Iterator<Item = f32>) -> f32 {
        heights
            .filter(|&height| self.can_hold(height))
            .fold(0.0, f32::max)
    }

    /// Moves `y` to the next page if `height` does not fit below it but fits on a whole page.
    fn make_room(self, y: f32, height: f32) -> f32 {
        if self.fits(y, height) || !self.can_hold(height) {
            y
        } else {
            self.next_top(y)
        }
    }
}

/// Moves blocks so that none is cut where it must not be.
pub(crate) fn split_over_pages(blocks: &mut [Block<'_>], pages: Pages) {
    let pages = Pages {
        start: first_top(blocks),
        ..pages
    };
    place_children(blocks, 0.0, pages);
    move_absolute_blocks(blocks, Movement::default());
}

/// The top of the first component inside all boxes that start with it.
fn first_top(blocks: &[Block<'_>]) -> f32 {
    let Some(&first) = in_flow_order(blocks).first() else {
        return 0.0;
    };
    match &blocks[first].content {
        BlockContent::Children(children) if !children.is_empty() => {
            first_top(children).max(blocks[first].y)
        }
        _ => blocks[first].y,
    }
}

/// How far the edges of a block moved down.
#[derive(Clone, Copy, Default)]
struct Movement {
    top: f32,
    bottom: f32,
}

/// Places blocks that were laid out together and returns how the space they share moved.
///
/// A block moves as far as the blocks above it. Blocks beside each other move
/// independently, so the columns of a row can break at different lines.
fn place_children(blocks: &mut [Block<'_>], shift: f32, pages: Pages) -> Movement {
    let order = in_flow_order(blocks);
    let mut finished = order.clone();
    finished.sort_by(|&a, &b| blocks[a].old_bottom.total_cmp(&blocks[b].old_bottom));
    let mut finished = finished.into_iter().peekable();

    let starts: Vec<f32> = order
        .iter()
        .map(|&index| smallest_start(&blocks[index], pages))
        .collect();
    let old_bottom = order
        .iter()
        .map(|&index| blocks[index].old_bottom)
        .fold(f32::NEG_INFINITY, f32::max);
    let mut new_bottom = old_bottom + shift;
    let mut passed = shift;

    for (position, &index) in order.iter().enumerate() {
        let top = blocks[index].y;
        while let Some(above) =
            finished.next_if(|&above| blocks[above].old_bottom <= top + TOLERANCE)
        {
            passed = passed.max(blocks[above].bottom() - blocks[above].old_bottom);
        }
        let needed = height_with_next(blocks, &order, &starts, position, pages);
        let target = pages.make_room(top + passed, needed);
        place(&mut blocks[index], target, pages);
        new_bottom = new_bottom.max(blocks[index].bottom());
    }

    stretch_to(blocks, &order, old_bottom, new_bottom);
    Movement {
        top: shift,
        bottom: if order.is_empty() {
            shift
        } else {
            new_bottom - old_bottom
        },
    }
}

/// Blocks from top to bottom, without those that are placed separately.
fn in_flow_order(blocks: &[Block<'_>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..blocks.len())
        .filter(|&index| !blocks[index].is_out_of_flow())
        .collect();
    order.sort_by(|&a, &b| blocks[a].y.total_cmp(&blocks[b].y));
    order
}

/// Blocks that reached the bottom of a row still do after the row became taller.
fn stretch_to(blocks: &mut [Block<'_>], order: &[usize], old_bottom: f32, new_bottom: f32) {
    let movement = new_bottom - old_bottom;
    for &index in order {
        let block = &mut blocks[index];
        let reached_bottom = (block.old_bottom - old_bottom).abs() <= TOLERANCE;
        if reached_bottom
            && movement > 0.0
            && matches!(
                block.content,
                BlockContent::Children(_) | BlockContent::Divider(_)
            )
        {
            block.height = new_bottom - block.y;
        }
    }
}

/// Whether the block or the first one in it starts a new page.
fn starts_page(block: &Block<'_>) -> bool {
    block.style.breaks.before
        || match &block.content {
            BlockContent::Children(children) => {
                let first = in_flow_order(children).first().copied();
                first.is_some_and(|first| starts_page(&children[first]))
            }
            _ => false,
        }
}

/// Moves a block to `y` and splits its content.
fn place(block: &mut Block<'_>, y: f32, pages: Pages) {
    let breaks = block.style.breaks;
    let mut target = y;
    if starts_page(block) && !pages.is_top(y) {
        target = pages.next_top(y);
    }

    let shift = target - block.y;
    let pages = if pages.is_top(target) {
        let start = first_top(std::slice::from_ref(block)) + shift;
        Pages { start, ..pages }
    } else {
        pages
    };
    let stays_whole = breaks.keep_together && pages.can_hold(block.height);
    let growth = match &mut block.content {
        content if stays_whole => {
            translate_content(content, shift);
            0.0
        }
        BlockContent::Children(children) => {
            let movement = place_children(children, shift, pages);
            movement.bottom - movement.top
        }
        BlockContent::Text(text) => place_lines(text, shift, pages),
        BlockContent::Table(table) => place_rows(table, shift, pages),
        BlockContent::Picture(picture) => {
            picture.area.y += shift;
            0.0
        }
        BlockContent::Divider(_) => 0.0,
    };
    block.y += shift;
    block.height += growth.max(0.0);
}

pub(crate) fn translate(blocks: &mut [Block<'_>], shift: f32) {
    for block in blocks.iter_mut().filter(|block| !block.is_out_of_flow()) {
        block.y += shift;
        translate_content(&mut block.content, shift);
    }
}

pub(crate) fn translate_content(content: &mut BlockContent<'_>, shift: f32) {
    match content {
        BlockContent::Children(children) => translate(children, shift),
        BlockContent::Text(text) => translate_lines(text, shift),
        BlockContent::Table(table) => translate_rows(table, 0..table.rows.len(), shift),
        BlockContent::Picture(picture) => picture.area.y += shift,
        BlockContent::Divider(_) => {}
    }
}

fn translate_rows(table: &mut TableRows<'_>, rows: Range<usize>, shift: f32) {
    for row in &mut table.rows[rows] {
        row.top += shift;
        translate(&mut row.cells, shift);
    }
}

/// Places table rows and returns how much taller the table became.
///
/// Rows stay in one piece if they fit on a page. Each page starts with a copy
/// of the header, unless the header takes up half of a page.
fn place_rows(table: &mut TableRows<'_>, shift: f32, pages: Pages) -> f32 {
    let header_height = table.header_height();
    let repeats_header = table.header_count > 0 && header_height < pages.height / 2.0;
    let old_bottom = table.rows.last().map_or(0.0, TableRow::bottom);
    let (first, copy_height) = if repeats_header {
        translate_rows(table, 0..table.header_count, shift);
        (table.header_count, header_height)
    } else {
        (0, 0.0)
    };

    let mut moved = shift;
    let mut start = first;
    // Where rows begin on the current page. A row there cannot move further up.
    let mut page_start = f32::NEG_INFINITY;
    while start < table.rows.len() {
        let end = table.group_end(start);
        let top = table.rows[start].top + moved;
        let height = table.rows[end - 1].bottom() - table.rows[start].top;
        let fits_on_a_page = pages.can_hold(height + copy_height);

        let is_below_others = start > first && top > page_start + TOLERANCE;
        let page_top = if is_below_others && pages.is_top(top) {
            Some(top)
        } else if top > page_start + TOLERANCE && fits_on_a_page && !pages.fits(top, height) {
            Some(pages.next_top(top))
        } else {
            None
        };
        if let Some(page_top) = page_top {
            if repeats_header {
                table.header_copies.push(page_top);
            }
            page_start = page_top + copy_height;
            moved = page_start - table.rows[start].top;
        }
        if fits_on_a_page {
            translate_rows(table, start..end, moved);
        } else {
            moved += split_rows(table, start..end, moved, pages);
        }
        start = end;
    }
    table.rows.last().map_or(0.0, TableRow::bottom) - old_bottom - shift
}

/// Splits rows that are taller than a page and returns how much taller they became.
fn split_rows(table: &mut TableRows<'_>, rows: Range<usize>, shift: f32, pages: Pages) -> f32 {
    let rows = &mut table.rows[rows];
    let counts: Vec<usize> = rows.iter().map(|row| row.cells.len()).collect();
    let mut cells: Vec<Block> = rows
        .iter_mut()
        .flat_map(|row| std::mem::take(&mut row.cells))
        .collect();
    let movement = place_children(&mut cells, shift, pages);

    let mut cells = cells.into_iter();
    for (row, count) in rows.iter_mut().zip(counts) {
        row.cells = cells.by_ref().take(count).collect();
    }
    let end = rows.last().map_or(0.0, TableRow::bottom) + movement.bottom;
    follow_cells(rows, shift, end);
    movement.bottom - movement.top
}

/// Moves rows to where their cells are now. The last row ends at `end`.
fn follow_cells(rows: &mut [TableRow<'_>], shift: f32, end: f32) {
    let mut above = f32::NEG_INFINITY;
    for row in &mut *rows {
        let own_end = row.bottom() + TOLERANCE;
        let ends_here = |cell: &&Block<'_>| cell.old_bottom <= own_end;
        let new_bottom = row.cells.iter().filter(ends_here).map(Block::bottom);
        let new_bottom = new_bottom.max_by(f32::total_cmp);

        let new_top = row.cells.iter().map(|cell| cell.y).min_by(f32::total_cmp);
        // Only cells from rows above are in a row without a top of its own.
        let top = new_top.unwrap_or(row.top + shift).max(above);
        row.height = new_bottom.map_or(f32::INFINITY, |bottom| bottom - top);
        row.top = top;
        above = top;
    }
    let mut below = end;
    for row in rows.iter_mut().rev() {
        row.top = row.top.min(below);
        row.height = row.height.clamp(0.0, below - row.top);
        below = row.top;
    }
}

fn translate_lines(text: &mut TextLines, shift: f32) {
    for top in &mut text.tops {
        *top += shift;
    }
}

/// Places lines and returns how much taller the text became.
fn place_lines(text: &mut TextLines, shift: f32, pages: Pages) -> f32 {
    translate_lines(text, shift);
    let count = text.lines.len();
    let mut growth = 0.0;
    let mut start = 0;
    if count > 0 {
        let needed = first_lines_height(text, pages);
        growth = pages.make_room(text.tops[0], needed) - text.tops[0];
    }
    while start < count {
        let taken = lines_for_page(text, start, growth, pages);
        for top in &mut text.tops[start..start + taken] {
            *top += growth;
        }
        start += taken;
        if let Some(&next) = text.tops.get(start) {
            growth += pages.next_top(text.tops[start - 1]) - (next + growth);
        }
    }
    growth
}

/// The height of the lines that must not be separated from the first one.
fn first_lines_height(text: &TextLines, pages: Pages) -> f32 {
    let count = text.lines.len();
    let together = if count < 2 * MIN_LINES_TOGETHER {
        count
    } else {
        MIN_LINES_TOGETHER
    };
    let height = text.lines[..together].iter().map(Line::height).sum();
    if pages.can_hold(height) {
        height
    } else {
        text.lines[0].height()
    }
}

/// How many lines from `start` go on the current page. At least one.
fn lines_for_page(text: &TextLines, start: usize, growth: f32, pages: Pages) -> usize {
    let left = text.lines.len() - start;
    let first_top = text.tops[start] + growth;
    let page_end = pages.next_top(first_top) + TOLERANCE;
    let fitting = (start..text.lines.len())
        .take_while(|&index| text.tops[index] + growth + text.lines[index].height() <= page_end)
        .count();
    if fitting >= left {
        return left;
    }

    let left_for_next = left - fitting;
    let missing = MIN_LINES_TOGETHER.saturating_sub(left_for_next);
    if fitting >= missing + MIN_LINES_TOGETHER {
        fitting - missing
    } else {
        fitting.max(1)
    }
}

/// The height that a block needs on its page, including the start of the next
/// block if both have to stay together. `starts` has the smallest start of each
/// block in `order`.
fn height_with_next(
    blocks: &[Block<'_>],
    order: &[usize],
    starts: &[f32],
    position: usize,
    pages: Pages,
) -> f32 {
    let partner = last_kept_together(blocks, order, position);
    let alone = starts[position];
    let next = &blocks[order[partner]];
    if starts_page(next) {
        return alone;
    }
    let together = next.y - blocks[order[position]].y + starts[partner];
    if pages.can_hold(together) {
        together.max(alone)
    } else {
        alone
    }
}

/// The first block from `position` that does not have to stay with the next one.
fn last_kept_together(blocks: &[Block<'_>], order: &[usize], position: usize) -> usize {
    (position..order.len())
        .find(|&next| !blocks[order[next]].style.breaks.keep_with_next)
        .unwrap_or(position)
}

/// The height of the part of a block that cannot be split from its top.
fn smallest_start(block: &Block<'_>, pages: Pages) -> f32 {
    let start = match &block.content {
        _ if block.style.breaks.keep_together && pages.can_hold(block.height) => block.height,
        BlockContent::Text(text) if text.lines.is_empty() => block.height,
        BlockContent::Text(text) => text.tops[0] - block.y + first_lines_height(text, pages),
        BlockContent::Children(children) => smallest_start_of_children(block, children, pages),
        BlockContent::Table(table) => smallest_start_of_rows(block, table, pages),
        BlockContent::Picture(_) | BlockContent::Divider(_) => block.height,
    };
    if block.first_line().is_some() {
        return start;
    }
    let marker_heights = block.markers.iter().map(Marker::height);
    marker_heights.fold(start, f32::max)
}

/// A header is never alone at the end of a page.
fn smallest_start_of_rows(block: &Block<'_>, table: &TableRows<'_>, pages: Pages) -> f32 {
    if table.rows.is_empty() {
        return block.height;
    }
    let start_through = |first: usize| {
        let last = &table.rows[table.group_end(first) - 1];
        if pages.can_hold(last.bottom() - block.y) {
            return last.bottom() - block.y;
        }
        let row = &table.rows[first];
        let starts = row
            .cells
            .iter()
            .map(|cell| cell.y - block.y + smallest_start(cell, pages));
        pages.tallest_that_fits(starts).max(row.top - block.y)
    };

    if table.header_count < table.rows.len() {
        let with_body = start_through(table.header_count);
        if pages.can_hold(with_body) {
            return with_body;
        }
    }
    start_through(0)
}

fn smallest_start_of_children(block: &Block<'_>, children: &[Block<'_>], pages: Pages) -> f32 {
    let order = in_flow_order(children);
    let Some(first) = order.first().map(|&index| &children[index]) else {
        // A box without content is drawn in one piece.
        return block.height;
    };

    let first_row_end = first.bottom() - TOLERANCE;
    let in_first_row = order
        .iter()
        .skip(1)
        .take_while(|&&index| children[index].y < first_row_end)
        .count();
    let last = last_kept_together(children, &order, in_first_row).max(in_first_row);
    let starts: Vec<f32> = order[..=last]
        .iter()
        .map(|&index| smallest_start(&children[index], pages))
        .collect();
    let heights = (0..=in_first_row).map(|position| {
        children[order[position]].y - block.y
            + height_with_next(children, &order, &starts, position, pages)
    });
    pages.tallest_that_fits(heights)
}

/// Absolute blocks follow the block they are placed relative to.
fn move_absolute_blocks(blocks: &mut [Block<'_>], positioned: Movement) {
    for block in blocks {
        let mut moved = 0.0;
        if block.is_out_of_flow() {
            let inset = block.style.inset;
            let has_bottom = inset.bottom != Dimension::Auto;
            let has_top = inset.top != Dimension::Auto;
            if has_top && has_bottom && block.style.height == Dimension::Auto {
                block.height += positioned.bottom - positioned.top;
            }
            let shift = if has_bottom && !has_top {
                positioned.bottom
            } else {
                positioned.top
            };
            block.y += shift;
            moved = shift;
            translate_content(&mut block.content, shift);
        }
        let inner = match block.style.position {
            Position::Static => positioned,
            Position::Relative => Movement {
                top: block.y - block.old_y,
                bottom: block.bottom() - block.old_bottom,
            },
            Position::Absolute => Movement {
                top: moved,
                bottom: moved,
            },
        };
        for group in block.content.groups_mut() {
            move_absolute_blocks(group, inner);
        }
    }
}
