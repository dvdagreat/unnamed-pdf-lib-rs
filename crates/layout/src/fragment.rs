//! Splits an endless page into real ones.
//!
//! Content that would cross the end of a page moves down to the next one, and
//! everything below it moves along.

use std::ops::Range;

use document::{Dimension, Position};
use text::Line;

use crate::tree::{Block, BlockContent, TableRow, TableRows, TextLines};

/// Differences below this many points are rounding noise.
const TOLERANCE: f32 = 0.01;

/// A page never ends or starts with a single line of a longer paragraph.
const MIN_LINES_TOGETHER: usize = 2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pages {
    pub(crate) height: f32,
}

impl Pages {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn index_at(self, y: f32) -> usize {
        ((y + TOLERANCE) / self.height).max(0.0) as usize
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
        self.top_of(self.index_at(y) + 1)
    }

    fn is_top(self, y: f32) -> bool {
        (y - self.top_of(self.index_at(y))).abs() <= TOLERANCE
    }

    fn fits(self, y: f32, height: f32) -> bool {
        y + height <= self.next_top(y) + TOLERANCE
    }

    /// Moves `y` to the next page if `height` does not fit below it but fits on a whole page.
    fn make_room(self, y: f32, height: f32) -> f32 {
        if self.fits(y, height) || height > self.height + TOLERANCE {
            y
        } else {
            self.next_top(y)
        }
    }
}

/// Moves blocks so that none is cut where it must not be.
pub(crate) fn split_over_pages(blocks: &mut [Block<'_>], pages: Pages) {
    place_children(blocks, 0.0, pages);
    move_absolute_blocks(blocks, Movement::default());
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
        let needed = height_with_next(blocks, &order[position..]);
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

/// Moves a block to `y` and splits its content.
fn place(block: &mut Block<'_>, y: f32, pages: Pages) {
    let breaks = block.style.breaks;
    let mut target = y;
    if breaks.before && !pages.is_top(y) {
        target = pages.next_top(y);
    }

    let shift = target - block.y;
    let stays_whole = breaks.keep_together && block.height <= pages.height + TOLERANCE;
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
/// of the header.
fn place_rows(table: &mut TableRows<'_>, shift: f32, pages: Pages) -> f32 {
    let header_height = table.header_height();
    let repeats_header = table.header_count > 0 && header_height < pages.height / 2.0;
    let old_bottom = table.rows.last().map_or(0.0, TableRow::bottom);
    translate_rows(table, 0..table.header_count, shift);

    let copy_height = if repeats_header { header_height } else { 0.0 };
    let mut moved = shift;
    let mut start = table.header_count;
    // Where rows begin on the current page. A row there cannot move further up.
    let mut page_start = f32::NEG_INFINITY;
    while start < table.rows.len() {
        let end = table.group_end(start);
        let top = table.rows[start].top + moved;
        let height = table.rows[end - 1].bottom() - table.rows[start].top;
        let fits_on_a_page = height + copy_height <= pages.height + TOLERANCE;

        let is_below_others = start > table.header_count && top > page_start + TOLERANCE;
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
    let mut end = f32::NEG_INFINITY;
    for (row, count) in rows.iter_mut().zip(counts) {
        row.cells = cells.by_ref().take(count).collect();
        let tops = row.cells.iter().map(|cell| cell.y);
        row.top = tops.fold(f32::INFINITY, f32::min).max(end);
        let bottoms = row.cells.iter().map(Block::bottom);
        end = bottoms.fold(row.top, f32::max);
        row.height = end - row.top;
    }
    movement.bottom - movement.top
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
        let needed = first_lines_height(text);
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
fn first_lines_height(text: &TextLines) -> f32 {
    let count = text.lines.len();
    let together = if count < 2 * MIN_LINES_TOGETHER {
        count
    } else {
        MIN_LINES_TOGETHER
    };
    text.lines[..together].iter().map(Line::height).sum()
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

/// The height that the first of `order` needs on its page, including the start
/// of the next block if both have to stay together.
fn height_with_next(blocks: &[Block<'_>], order: &[usize]) -> f32 {
    let first = &blocks[order[0]];
    let partner = order
        .iter()
        .find(|&&index| !blocks[index].style.breaks.keep_with_next)
        .map_or(first, |&index| &blocks[index]);
    if partner.style.breaks.before {
        return smallest_start(first);
    }
    partner.y - first.y + smallest_start(partner)
}

/// The height of the part of a block that cannot be split from its top.
fn smallest_start(block: &Block<'_>) -> f32 {
    if block.style.breaks.keep_together {
        return block.height;
    }
    match &block.content {
        BlockContent::Text(text) if text.lines.is_empty() => block.height,
        BlockContent::Text(text) => text.tops[0] - block.y + first_lines_height(text),
        BlockContent::Children(children) => smallest_start_of_children(block, children),
        BlockContent::Table(table) => smallest_start_of_rows(block, table),
        BlockContent::Picture(_) | BlockContent::Divider(_) => block.height,
    }
}

/// A header is never alone at the end of a page.
fn smallest_start_of_rows(block: &Block<'_>, table: &TableRows<'_>) -> f32 {
    let Some(first) = table.rows.first() else {
        return block.height;
    };
    let last = if table.header_count < table.rows.len() {
        table.group_end(table.header_count) - 1
    } else {
        table.rows.len() - 1
    };
    first.top - block.y + table.rows[last].bottom() - first.top
}

fn smallest_start_of_children(block: &Block<'_>, children: &[Block<'_>]) -> f32 {
    let order = in_flow_order(children);
    let Some(first) = order.first().map(|&index| &children[index]) else {
        // A box without content is drawn in one piece.
        return block.height;
    };

    let first_row_end = first.bottom() - TOLERANCE;
    (0..order.len())
        .take_while(|&position| position == 0 || children[order[position]].y < first_row_end)
        .map(|position| {
            children[order[position]].y - block.y + height_with_next(children, &order[position..])
        })
        .fold(0.0, f32::max)
}

/// Absolute blocks follow the block they are placed relative to.
fn move_absolute_blocks(blocks: &mut [Block<'_>], positioned: Movement) {
    for block in blocks {
        let mut moved = 0.0;
        if block.is_out_of_flow() {
            let inset = block.style.inset;
            let hangs_from_bottom = inset.top == Dimension::Auto && inset.bottom != Dimension::Auto;
            let shift = if hangs_from_bottom {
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
