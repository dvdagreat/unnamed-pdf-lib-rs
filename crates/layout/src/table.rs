//! Sizes the columns and rows of a table.
//!
//! Each cell is laid out by itself in a workspace that all cells share. Between
//! the steps only the prepared content of a cell is kept, which saves memory.

use std::ops::Range;
use std::sync::LazyLock;

use document::{
    Cell, Color, ColumnWidth, Edges, ReadingDirection, Row, Table, TextStyle, VerticalAlign,
};
use taffy::{AvailableSpace, LengthPercentage, NodeId, TaffyTree};
use text::TextSize;

use crate::LayoutError;
use crate::collect::{Collector, Origin, Surroundings};
use crate::fragment::translate_content;
use crate::geometry::{require_valid, require_valid_edges};
use crate::nodes::{Tree, add_container, compute, take_leaves};
use crate::prepare::{Around, Leaf, Preparer};
use crate::style::container_style;
use crate::tags::{CellNames, TagKind};
use crate::text_block::{Inherited, WidthLimit};
use crate::tree::{Findings, TableRow, TableRows};

/// The same limit as in browsers.
const MOST_COLUMNS_IN_A_CELL: usize = 1000;

/// Added where a row has fewer cells than the table has columns.
static EMPTY_CELL: LazyLock<Cell> = LazyLock::new(Cell::default);

pub(crate) struct PreparedTable<'a> {
    table: &'a Table,
    direction: ReadingDirection,
    /// Holds one cell at a time.
    workspace: Tree<'a>,
    /// Ordered by row.
    cells: Vec<PlacedCell<'a>>,
    row_count: usize,
    columns: Vec<ColumnRange>,
    /// The latest result, because the layout engine asks for the same width repeatedly.
    sized: Option<Sized>,
}

struct PlacedCell<'a> {
    place: CellPlace<'a>,
    element: Option<&'a str>,
    leaves: Vec<Leaf<'a>>,
}

impl<'a> PlacedCell<'a> {
    /// Moves the cell into the workspace.
    fn enter(
        &mut self,
        table: &Table,
        direction: ReadingDirection,
        workspace: &mut Tree<'a>,
        width: taffy::Dimension,
    ) -> Result<NodeId, LayoutError> {
        let content = &self.place.cell.content;
        let mut style = container_style(content, direction)?;
        style.padding = padding_of(self.place.cell.padding_in(table))?;
        if width != taffy::Dimension::auto() {
            style.size.width = width;
        }
        workspace.clear();
        let mut leaves = std::mem::take(&mut self.leaves).into_iter();
        add_container(workspace, content, style, direction, &mut leaves)
    }

    fn leave(&mut self, workspace: &mut Tree<'a>, node: NodeId) -> Result<(), LayoutError> {
        self.leaves.reserve_exact(1);
        take_leaves(workspace, node, &mut self.leaves)
    }
}

/// The width of a column without splitting words and without breaking lines.
#[derive(Clone, Copy, Default)]
struct ColumnRange {
    width: ColumnWidth,
    narrowest: f32,
    widest: f32,
}

struct Sized {
    width: f32,
    column_widths: Vec<f32>,
    row_heights: Vec<f32>,
}

impl<'a> PreparedTable<'a> {
    pub(crate) fn new(
        table: &'a Table,
        preparer: &mut Preparer<'a, '_, '_>,
        around: Around<'a, '_>,
    ) -> Result<Self, LayoutError> {
        if let Some(lines) = table.lines {
            require_valid("table line width", lines.width)?;
        }
        let places = place_cells(table);
        let mut prepared = Self {
            table,
            direction: preparer.context.direction,
            workspace: TaffyTree::new(),
            row_count: table.header.len() + table.rows.len(),
            columns: column_ranges(table, places.column_count)?,
            cells: prepare_cells(table, places, preparer, around)?,
            sized: None,
        };
        prepared.measure_columns()?;
        Ok(prepared)
    }

    /// Finds how wide automatic columns have to be and would like to be.
    fn measure_columns(&mut self) -> Result<(), LayoutError> {
        let mut wide_cells = Vec::new();
        for cell in &mut self.cells {
            let columns = cell.place.column_range();
            let is_automatic = self.columns[columns.clone()]
                .iter()
                .any(|column| column.width == ColumnWidth::Auto);
            if !is_automatic {
                continue;
            }
            let workspace = &mut self.workspace;
            let node = cell.enter(
                self.table,
                self.direction,
                workspace,
                taffy::Dimension::auto(),
            )?;
            let narrowest = width_at(workspace, node, AvailableSpace::MinContent)?;
            let widest = width_at(workspace, node, AvailableSpace::MaxContent)?;
            cell.leave(workspace, node)?;

            if cell.place.columns == 1 {
                let column = &mut self.columns[cell.place.column];
                column.narrowest = column.narrowest.max(narrowest);
                column.widest = column.widest.max(widest);
            } else {
                wide_cells.push((columns, narrowest, widest));
            }
        }
        for (columns, narrowest, widest) in wide_cells {
            let columns = &mut self.columns[columns];
            share_missing_width(columns, narrowest, |column| &mut column.narrowest);
            share_missing_width(columns, widest, |column| &mut column.widest);
        }
        for column in &mut self.columns {
            column.widest = column.widest.max(column.narrowest);
        }
        Ok(())
    }

    pub(crate) fn measure(&mut self, limit: WidthLimit) -> Result<TextSize, LayoutError> {
        let width = match limit {
            WidthLimit::Exact(width) => width,
            WidthLimit::Narrowest => self.columns.iter().map(|column| column.narrowest).sum(),
            WidthLimit::Unlimited => self.columns.iter().map(|column| column.widest).sum(),
        };
        let sized = self.size_to(width)?;
        Ok(TextSize {
            width: sized.column_widths.iter().sum(),
            height: sized.row_heights.iter().sum(),
            first_baseline: None,
        })
    }

    #[allow(clippy::float_cmp)]
    fn size_to(&mut self, width: f32) -> Result<&Sized, LayoutError> {
        let is_known = self
            .sized
            .as_ref()
            .is_some_and(|sized| sized.width == width);
        let sized = match self.sized.take().filter(|_| is_known) {
            Some(sized) => sized,
            None => self.compute_sizes(width)?,
        };
        Ok(self.sized.insert(sized))
    }

    fn compute_sizes(&mut self, width: f32) -> Result<Sized, LayoutError> {
        let column_widths = share_width(&self.columns, width);
        let mut row_heights = vec![0.0_f32; self.row_count];
        let mut tall_cells = Vec::new();
        for cell in &mut self.cells {
            let width = column_widths[cell.place.column_range()].iter().sum();
            let node = cell.enter(
                self.table,
                self.direction,
                &mut self.workspace,
                taffy::Dimension::length(width),
            )?;
            compute(&mut self.workspace, node, AvailableSpace::Definite(width))?;
            let height = self.workspace.layout(node)?.size.height;
            cell.leave(&mut self.workspace, node)?;

            if cell.place.rows == 1 {
                let row_height = &mut row_heights[cell.place.row];
                *row_height = row_height.max(height);
            } else {
                tall_cells.push((cell.place.row_range(), height));
            }
        }
        for (rows, height) in tall_cells {
            let missing = height - row_heights[rows.clone()].iter().sum::<f32>();
            row_heights[rows.end - 1] += missing.max(0.0);
        }
        Ok(Sized {
            width,
            column_widths,
            row_heights,
        })
    }

    /// Turns the cells into blocks.
    pub(crate) fn place(
        mut self,
        findings: &mut Findings<'_>,
        around: Surroundings<'a>,
        width: f32,
    ) -> Result<TableRows<'a>, LayoutError> {
        self.size_to(width)?;
        let Some(Sized {
            column_widths,
            row_heights,
            ..
        }) = self.sized
        else {
            return Err(LayoutError::NoRoomForContent);
        };
        let table_width = column_widths.iter().sum::<f32>();
        let is_reversed = self.direction == ReadingDirection::RightToLeft;
        let table_x = if is_reversed {
            around.origin.x + width - table_width
        } else {
            around.origin.x
        };
        let column_starts = running_totals(0.0, &column_widths);
        let row_tops = running_totals(around.origin.y, &row_heights);
        let mut rows: Vec<TableRow> = (0..self.row_count)
            .map(|index| TableRow {
                top: row_tops[index],
                height: row_heights[index],
                background: row_background(self.table, index),
                cells: Vec::with_capacity(self.columns.len()),
                joins_next: false,
            })
            .collect();

        for mut cell in self.cells {
            let width = column_widths[cell.place.column_range()].iter().sum();
            let node = cell.enter(
                self.table,
                self.direction,
                &mut self.workspace,
                taffy::Dimension::length(width),
            )?;
            compute(&mut self.workspace, node, AvailableSpace::Definite(width))?;

            let place = &cell.place;
            let origin = Origin {
                x: table_x
                    + if is_reversed {
                        table_width - column_starts[place.column + place.columns]
                    } else {
                        column_starts[place.column]
                    },
                y: row_tops[place.row],
            };
            let inside = Surroundings {
                element: cell.element,
                origin,
                ..around
            };
            let mut collector = Collector {
                tree: &mut self.workspace,
                findings,
            };
            let mut block = collector.collect_container(&place.cell.content, node, inside)?;
            let height = row_tops[place.row + place.rows] - origin.y;
            let free = height - block.height;
            let align = place.cell.vertical_align;
            let shift = match align.unwrap_or(self.table.vertical_align) {
                VerticalAlign::Top => 0.0,
                VerticalAlign::Middle => free / 2.0,
                VerticalAlign::Bottom => free,
            };
            translate_content(&mut block.content, shift);
            block.height = height;
            block.old_bottom = origin.y + height;
            rows[place.row].cells.push(block);
            for row in &mut rows[place.row..place.row + place.rows - 1] {
                row.joins_next = true;
            }
        }

        Ok(TableRows {
            x: table_x,
            width: table_width,
            header_count: self.table.header.len(),
            rows,
            lines: self.table.lines,
            header_copies: Vec::new(),
        })
    }
}

/// Where each cell goes, before it is laid out.
struct CellPlaces<'a> {
    places: Vec<CellPlace<'a>>,
    column_count: usize,
}

struct CellPlace<'a> {
    cell: &'a Cell,
    row: usize,
    column: usize,
    /// At least one, and not past the end of the table.
    rows: usize,
    columns: usize,
}

impl CellPlace<'_> {
    fn column_range(&self) -> Range<usize> {
        self.column..self.column + self.columns
    }

    fn row_range(&self) -> Range<usize> {
        self.row..self.row + self.rows
    }
}

/// Puts each cell in the first column that is still free, as in HTML.
fn place_cells(table: &Table) -> CellPlaces<'_> {
    let rows: Vec<&Row> = table.header.iter().chain(&table.rows).collect();
    // A header repeats on later pages, so its cells do not reach into the body.
    let last_row = |row: usize| {
        if row < table.header.len() {
            table.header.len()
        } else {
            rows.len()
        }
    };

    let mut places = Vec::new();
    // For each column, the first row that is free.
    let mut free_from = vec![0; table.columns.len()];
    for (row, cells) in rows.iter().enumerate() {
        let mut column = 0;
        for cell in &cells.cells {
            while free_from.get(column).is_some_and(|&free| free > row) {
                column += 1;
            }
            let columns = cell.column_span.clamp(1, MOST_COLUMNS_IN_A_CELL);
            let rows = cell.row_span.clamp(1, last_row(row) - row);
            if free_from.len() < column + columns {
                free_from.resize(column + columns, 0);
            }
            free_from[column..column + columns].fill(row + rows);
            places.push(CellPlace {
                cell,
                row,
                column,
                rows,
                columns,
            });
            column += columns;
        }
    }
    let column_count = merge_columns(&mut places, table.columns.len(), free_from.len());
    add_empty_cells(&mut places, rows.len(), column_count);
    CellPlaces {
        places,
        column_count,
    }
}

/// Merges each column that no cell starts in with the one before it, unless the
/// table names it. Such columns come from spans that are larger than the table.
fn merge_columns(places: &mut [CellPlace<'_>], named: usize, count: usize) -> usize {
    let mut is_kept = vec![false; count];
    is_kept[..named].fill(true);
    for place in &*places {
        is_kept[place.column] = true;
    }
    // For each column and the end of the table, how many columns are kept before it.
    let mut kept_before = Vec::with_capacity(count + 1);
    kept_before.push(0);
    for is_kept in is_kept {
        kept_before.push(kept_before[kept_before.len() - 1] + usize::from(is_kept));
    }
    for place in places {
        let end = kept_before[place.column + place.columns];
        place.column = kept_before[place.column];
        place.columns = end - place.column;
    }
    kept_before[count]
}

/// Screen readers need the same number of columns in every row.
fn add_empty_cells(places: &mut Vec<CellPlace<'_>>, row_count: usize, column_count: usize) {
    let mut is_filled = vec![false; row_count * column_count];
    for place in &*places {
        for row in place.row..place.row + place.rows {
            let start = row * column_count + place.column;
            is_filled[start..start + place.columns].fill(true);
        }
    }
    let empty = is_filled
        .iter()
        .enumerate()
        .filter(|(_, is_filled)| !**is_filled)
        .map(|(index, _)| CellPlace {
            cell: &EMPTY_CELL,
            row: index / column_count,
            column: index % column_count,
            rows: 1,
            columns: 1,
        });
    places.extend(empty);
    places.sort_by_key(|place| (place.row, place.column));
}

fn prepare_cells<'a>(
    table: &'a Table,
    places: CellPlaces<'a>,
    preparer: &mut Preparer<'a, '_, '_>,
    around: Around<'a, '_>,
) -> Result<Vec<PlacedCell<'a>>, LayoutError> {
    let table_style = table.text_style.clone().or(around.text.style);
    let table_tag = preparer.add_tag(TagKind::Table, around.tag);
    let mut cells = Vec::with_capacity(places.places.len());
    let mut places = places.places.into_iter().peekable();
    let mut part_tag = None;

    for (index, row) in table.header.iter().chain(&table.rows).enumerate() {
        let is_header = index < table.header.len();
        if index == 0 || index == table.header.len() {
            let part = if is_header {
                TagKind::TableHeader
            } else {
                TagKind::TableBody
            };
            part_tag = preparer.add_tag(part, table_tag);
        }
        let row_tag = preparer.add_tag(TagKind::TableRow, part_tag);
        let row_style = row
            .text_style
            .clone()
            .or(&TextStyle {
                bold: is_header.then_some(true),
                ..TextStyle::default()
            })
            .or(&table_style);

        while let Some(place) = places.next_if(|place| place.row == index) {
            let align = table
                .columns
                .get(place.column)
                .and_then(|column| column.align)
                .unwrap_or(around.text.align);
            let content = &place.cell.content;
            let inside = Around {
                element: content.style.id.as_deref().or(around.element),
                text: Inherited {
                    style: &row_style,
                    align,
                },
                tag: preparer.add_tag(cell_tag(&place, is_header), row_tag),
                list_depth: 0,
                depth: around.depth,
            };
            let mut leaves = Vec::new();
            let inside = preparer.link(&content.style, inside);
            preparer.prepare_container(content, inside, &mut leaves)?;
            cells.push(PlacedCell {
                place,
                element: inside.element,
                leaves,
            });
        }
    }
    Ok(cells)
}

fn cell_tag(place: &CellPlace<'_>, is_header: bool) -> TagKind {
    let names = if is_header {
        Some(CellNames::Column)
    } else {
        place.cell.names_row.then_some(CellNames::Row)
    };
    TagKind::TableCell {
        names,
        column_span: place.columns,
        row_span: place.rows,
    }
}

fn padding_of(edges: Edges) -> Result<taffy::Rect<LengthPercentage>, LayoutError> {
    require_valid_edges("cell padding", edges)?;
    Ok(taffy::Rect {
        left: LengthPercentage::length(edges.left.points()),
        right: LengthPercentage::length(edges.right.points()),
        top: LengthPercentage::length(edges.top.points()),
        bottom: LengthPercentage::length(edges.bottom.points()),
    })
}

fn row_background(table: &Table, index: usize) -> Option<Color> {
    let Some(body_index) = index.checked_sub(table.header.len()) else {
        return table.header[index].background;
    };
    let stripe = table.stripes.filter(|_| body_index % 2 == 1);
    table.rows[body_index].background.or(stripe)
}

fn column_ranges(table: &Table, count: usize) -> Result<Vec<ColumnRange>, LayoutError> {
    let mut ranges = vec![ColumnRange::default(); count];
    for (range, column) in ranges.iter_mut().zip(&table.columns) {
        range.width = column.width;
        match column.width {
            ColumnWidth::Auto => {}
            ColumnWidth::Fixed(width) => {
                require_valid("column width", width)?;
                range.narrowest = width.points();
                range.widest = width.points();
            }
            ColumnWidth::Percent(value) | ColumnWidth::Share(value) => {
                require_valid("column width", document::pt(value))?;
            }
        }
    }
    Ok(ranges)
}

fn width_at(
    tree: &mut Tree<'_>,
    node: NodeId,
    available: AvailableSpace,
) -> Result<f32, LayoutError> {
    compute(tree, node, available)?;
    Ok(tree.layout(node)?.size.width)
}

/// Widens automatic columns until a cell that spans them fits.
#[allow(clippy::cast_precision_loss)]
fn share_missing_width(
    columns: &mut [ColumnRange],
    needed: f32,
    width_of: impl Fn(&mut ColumnRange) -> &mut f32,
) {
    let known: f32 = columns.iter_mut().map(|column| *width_of(column)).sum();
    let automatic = columns
        .iter()
        .filter(|column| column.width == ColumnWidth::Auto)
        .count();
    let extra = (needed - known).max(0.0) / automatic.max(1) as f32;
    for column in columns
        .iter_mut()
        .filter(|column| column.width == ColumnWidth::Auto)
    {
        *width_of(column) += extra;
    }
}

/// Divides the width of the table over its columns.
///
/// Fixed columns and percentages come first. Automatic ones get what their
/// content needs, and shares divide the rest.
fn share_width(columns: &[ColumnRange], width: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = columns
        .iter()
        .map(|column| match column.width {
            ColumnWidth::Fixed(fixed) => fixed.points(),
            ColumnWidth::Percent(percent) => width * percent / 100.0,
            ColumnWidth::Auto | ColumnWidth::Share(_) => 0.0,
        })
        .collect();
    let free = (width - widths.iter().sum::<f32>()).max(0.0);

    let mut automatic: Vec<usize> = (0..columns.len())
        .filter(|&index| columns[index].width == ColumnWidth::Auto)
        .collect();
    let shares: f32 = columns.iter().filter_map(share_of).sum();
    let widest: f32 = automatic.iter().map(|&index| columns[index].widest).sum();

    let mut left = free;
    if widest <= free {
        // Without shares, the columns fill the table in proportion to their content.
        let stretch = if shares > 0.0 || widest <= 0.0 {
            1.0
        } else {
            // Columns that are next to nothing would get an endless width.
            (free / widest).min(f32::MAX)
        };
        for index in automatic {
            widths[index] = columns[index].widest * stretch;
            left -= widths[index];
        }
    } else {
        left -= satisfy_modest_columns(columns, &mut automatic, &mut widths, free);
        squeeze(columns, &automatic, &mut widths, left);
        left = 0.0;
    }
    for (width, column) in widths.iter_mut().zip(columns) {
        if let Some(share) = share_of(column).filter(|_| shares > 0.0) {
            *width = left.max(0.0) * share / shares;
        }
    }
    widths
}

fn share_of(column: &ColumnRange) -> Option<f32> {
    match column.width {
        ColumnWidth::Share(share) => Some(share),
        _ => None,
    }
}

/// Gives columns that need less than an equal part what they need, so that short
/// texts do not wrap because of long ones. Returns the width that they take.
#[allow(clippy::cast_precision_loss)]
fn satisfy_modest_columns(
    columns: &[ColumnRange],
    automatic: &mut Vec<usize>,
    widths: &mut [f32],
    free: f32,
) -> f32 {
    let mut left = free;
    loop {
        let equal_part = left / automatic.len().max(1) as f32;
        let needed_by_others = |index: usize| -> f32 {
            automatic
                .iter()
                .filter(|&&other| other != index)
                .map(|&other| columns[other].narrowest)
                .sum()
        };
        let modest = automatic.iter().position(|&index| {
            let widest = columns[index].widest;
            widest <= equal_part && widest + needed_by_others(index) <= left
        });
        let Some(position) = modest else {
            return free - left;
        };
        let index = automatic.remove(position);
        widths[index] = columns[index].widest;
        left -= widths[index];
    }
}

/// Divides too little width over columns. Words stay whole as long as they can.
fn squeeze(columns: &[ColumnRange], automatic: &[usize], widths: &mut [f32], free: f32) {
    let total = |width_of: fn(&ColumnRange) -> f32| -> f32 {
        automatic
            .iter()
            .map(|&index| width_of(&columns[index]))
            .sum()
    };
    let narrowest = total(|column| column.narrowest);
    let widest = total(|column| column.widest);
    // Rounding can leave exactly the width of columns that cannot become narrower.
    let part = if widest > narrowest {
        (free - narrowest) / (widest - narrowest)
    } else {
        0.0
    };
    for &index in automatic {
        let column = &columns[index];
        widths[index] = if free >= narrowest {
            column.narrowest + (column.widest - column.narrowest) * part
        } else {
            column.narrowest * free / narrowest
        };
    }
}

/// The start of each part and the end of the last one.
fn running_totals(start: f32, sizes: &[f32]) -> Vec<f32> {
    let mut totals = Vec::with_capacity(sizes.len() + 1);
    let mut total = start;
    totals.push(total);
    for size in sizes {
        total += size;
        totals.push(total);
    }
    totals
}

#[cfg(kani)]
mod proofs {
    use document::{ColumnWidth, pt};

    use super::{ColumnRange, share_width, squeeze};

    /// The longest side of a page.
    const LONGEST: f32 = 14_400.0;

    fn any_size() -> f32 {
        let size = kani::any();
        kani::assume((0.0..=LONGEST).contains(&size));
        size
    }

    fn any_column(width: ColumnWidth) -> ColumnRange {
        let (narrowest, widest) = (any_size(), any_size());
        kani::assume(narrowest <= widest);
        ColumnRange {
            width,
            narrowest,
            widest,
        }
    }

    fn any_width() -> ColumnWidth {
        match kani::any() {
            0_u8 => ColumnWidth::Fixed(pt(any_size())),
            1 => ColumnWidth::Percent(any_size()),
            2 => ColumnWidth::Share(any_size()),
            _ => ColumnWidth::Auto,
        }
    }

    fn assert_real(widths: &[f32]) {
        for width in widths {
            assert!(width.is_finite() && *width >= 0.0);
        }
    }

    fn squeeze_any<const COUNT: usize>() {
        let columns = [(); COUNT].map(|()| any_column(ColumnWidth::Auto));
        let indices = std::array::from_fn::<usize, COUNT, _>(|index| index);
        let free = any_size();
        kani::assume(free <= columns.iter().map(|column| column.widest).sum());
        let mut widths = [0.0; COUNT];
        squeeze(&columns, &indices, &mut widths, free);
        assert_real(&widths);
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn squeezing_two_columns() {
        squeeze_any::<2>();
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn squeezing_three_columns() {
        squeeze_any::<3>();
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn sharing_among_two_automatic_columns() {
        let columns = [(); 2].map(|()| any_column(ColumnWidth::Auto));
        assert_real(&share_width(&columns, any_size()));
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn sharing_among_two_columns_of_any_kind() {
        let columns = [(); 2].map(|()| any_column(any_width()));
        assert_real(&share_width(&columns, any_size()));
    }
}

#[cfg(test)]
mod tests {
    use document::ColumnWidth;

    use super::{ColumnRange, share_width};

    #[test]
    fn columns_that_are_next_to_nothing_get_a_real_width() {
        let column = ColumnRange {
            width: ColumnWidth::Auto,
            narrowest: 0.0,
            widest: f32::from_bits(1),
        };
        for columns in [vec![column], vec![column, ColumnRange::default()]] {
            for width in share_width(&columns, 500.0) {
                assert!((0.0..=500.0).contains(&width), "{width}");
            }
        }
    }
}
