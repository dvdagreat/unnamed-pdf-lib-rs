//! Sizes the columns and rows of a table.
//!
//! Each cell is laid out by itself, so the time grows in step with the number
//! of cells.

use std::sync::LazyLock;

use document::{Cell, Color, ColumnWidth, Edges, Row, Table, TextStyle, VerticalAlign};
use taffy::{AvailableSpace, LengthPercentage, NodeId, TaffyTree};

use crate::LayoutError;
use crate::builder::{Around, Origin, Surroundings, Tree, TreeBuilder, compute};
use crate::fragment::translate_content;
use crate::geometry::{require_valid, require_valid_edges};
use crate::style::container_style;
use crate::tags::{CellNames, TagId, TagKind};
use crate::text_block::{ContentSize, Inherited, WidthLimit};
use crate::tree::{TableRow, TableRows};

/// Added where a row has fewer cells than the table has columns.
static EMPTY_CELL: LazyLock<Cell> = LazyLock::new(Cell::default);

pub(crate) struct PreparedTable<'a> {
    table: &'a Table,
    tree: Tree<'a>,
    /// Ordered by row.
    cells: Vec<PlacedCell<'a>>,
    row_count: usize,
    columns: Vec<ColumnRange>,
    /// The latest result, because the layout engine asks for the same width repeatedly.
    sized: Option<Sized>,
}

struct PlacedCell<'a> {
    cell: &'a Cell,
    node: NodeId,
    element: Option<&'a str>,
    row: usize,
    column: usize,
    /// At least one, and not past the end of the table.
    rows: usize,
    columns: usize,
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
        builder: &mut TreeBuilder<'a, '_, '_>,
        around: Around<'a, '_>,
    ) -> Result<Self, LayoutError> {
        require_valid_edges("cell padding", table.cell_padding)?;
        if let Some(lines) = table.lines {
            require_valid("table line width", lines.width)?;
        }

        // The cells get a tree of their own, which the builder fills.
        let outer_tree = std::mem::replace(&mut builder.tree, TaffyTree::new());
        let placed = place_cells(table);
        let cells = add_cells(table, &placed, builder, around);
        let tree = std::mem::replace(&mut builder.tree, outer_tree);

        let mut prepared = Self {
            table,
            tree,
            cells: cells?,
            row_count: table.header.len() + table.rows.len(),
            columns: column_ranges(table, placed.column_count)?,
            sized: None,
        };
        prepared.measure_columns()?;
        Ok(prepared)
    }

    /// Finds how wide automatic columns have to be and would like to be.
    fn measure_columns(&mut self) -> Result<(), LayoutError> {
        let mut wide_cells = Vec::new();
        for (index, placed) in self.cells.iter().enumerate() {
            let columns = placed.column..placed.column + placed.columns;
            let is_automatic = self.columns[columns]
                .iter()
                .any(|column| column.width == ColumnWidth::Auto);
            if !is_automatic {
                continue;
            }
            let narrowest = cell_width(&mut self.tree, placed.node, AvailableSpace::MinContent)?;
            let widest = cell_width(&mut self.tree, placed.node, AvailableSpace::MaxContent)?;
            if placed.columns == 1 {
                let column = &mut self.columns[placed.column];
                column.narrowest = column.narrowest.max(narrowest);
                column.widest = column.widest.max(widest);
            } else {
                wide_cells.push((index, narrowest, widest));
            }
        }
        for (index, narrowest, widest) in wide_cells {
            let placed = &self.cells[index];
            let columns = &mut self.columns[placed.column..placed.column + placed.columns];
            share_missing_width(columns, narrowest, |column| &mut column.narrowest);
            share_missing_width(columns, widest, |column| &mut column.widest);
        }
        for column in &mut self.columns {
            column.widest = column.widest.max(column.narrowest);
        }
        Ok(())
    }

    pub(crate) fn measure(&mut self, limit: WidthLimit) -> Result<ContentSize, LayoutError> {
        let width = match limit {
            WidthLimit::Exact(width) => width,
            WidthLimit::Narrowest => self.columns.iter().map(|column| column.narrowest).sum(),
            WidthLimit::Unlimited => self.columns.iter().map(|column| column.widest).sum(),
        };
        let sized = self.size_to(width)?;
        Ok(ContentSize {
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
        for placed in &self.cells {
            let cell_width: f32 = column_widths[placed.column..placed.column + placed.columns]
                .iter()
                .sum();
            let mut style = self.tree.style(placed.node)?.clone();
            style.size.width = taffy::Dimension::length(cell_width);
            self.tree.set_style(placed.node, style)?;
            let available = taffy::Size {
                width: AvailableSpace::Definite(cell_width),
                height: AvailableSpace::MaxContent,
            };
            compute(&mut self.tree, placed.node, available)?;

            let height = self.tree.layout(placed.node)?.size.height;
            if placed.rows == 1 {
                row_heights[placed.row] = row_heights[placed.row].max(height);
            } else {
                tall_cells.push((placed.row..placed.row + placed.rows, height));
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
        builder: &mut TreeBuilder<'a, '_, '_>,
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
        let column_starts = running_totals(around.origin.x, &column_widths);
        let row_tops = running_totals(around.origin.y, &row_heights);
        let mut rows: Vec<TableRow> = (0..self.row_count)
            .map(|index| TableRow {
                top: row_tops[index],
                height: row_heights[index],
                background: row_background(self.table, index),
                cells: Vec::new(),
                joins_next: false,
            })
            .collect();

        let outer_tree = std::mem::replace(&mut builder.tree, self.tree);
        for placed in &self.cells {
            let origin = Origin {
                x: column_starts[placed.column],
                y: row_tops[placed.row],
            };
            let inside = Surroundings {
                element: placed.element,
                origin,
                ..around
            };
            let mut block = builder.collect_container(&placed.cell.content, placed.node, inside)?;
            let height = row_tops[placed.row + placed.rows] - origin.y;
            let free = height - block.height;
            let shift = match placed
                .cell
                .vertical_align
                .unwrap_or(self.table.vertical_align)
            {
                VerticalAlign::Top => 0.0,
                VerticalAlign::Middle => free / 2.0,
                VerticalAlign::Bottom => free,
            };
            translate_content(&mut block.content, shift);
            block.height = height;
            block.old_bottom = origin.y + height;
            rows[placed.row].cells.push(block);
            for row in &mut rows[placed.row..placed.row + placed.rows - 1] {
                row.joins_next = true;
            }
        }
        builder.tree = outer_tree;

        Ok(TableRows {
            x: around.origin.x,
            width: column_widths.iter().sum(),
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
    rows: usize,
    columns: usize,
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
            let columns = cell.column_span.max(1);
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
    let column_count = free_from.len();
    add_empty_cells(&mut places, rows.len(), column_count);
    CellPlaces {
        places,
        column_count,
    }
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

fn add_cells<'a>(
    table: &'a Table,
    placed: &CellPlaces<'a>,
    builder: &mut TreeBuilder<'a, '_, '_>,
    around: Around<'a, '_>,
) -> Result<Vec<PlacedCell<'a>>, LayoutError> {
    let table_style = table.text_style.clone().or(around.text.style);
    let table_tag = builder.add_tag(TagKind::Table, around.tag);
    let mut rows = table.header.iter().chain(&table.rows).enumerate();
    let mut places = placed.places.iter().peekable();
    let mut cells = Vec::with_capacity(placed.places.len());
    let mut part_tag = None;

    for (index, row) in &mut rows {
        let is_header = index < table.header.len();
        if index == 0 || index == table.header.len() {
            let part = if is_header {
                TagKind::TableHeader
            } else {
                TagKind::TableBody
            };
            part_tag = builder.add_tag(part, table_tag);
        }
        let row_tag = builder.add_tag(TagKind::TableRow, part_tag);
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
            let inside = Around {
                element: place.cell.content.style.id.as_deref().or(around.element),
                text: Inherited {
                    style: &row_style,
                    align,
                },
                tag: cell_tag(builder, place, is_header, row_tag),
            };
            cells.push(PlacedCell {
                cell: place.cell,
                node: add_cell(table, place.cell, builder, inside)?,
                element: inside.element,
                row: place.row,
                column: place.column,
                rows: place.rows,
                columns: place.columns,
            });
        }
    }
    Ok(cells)
}

fn cell_tag(
    builder: &mut TreeBuilder<'_, '_, '_>,
    place: &CellPlace<'_>,
    is_header: bool,
    row_tag: Option<TagId>,
) -> Option<TagId> {
    let names = if is_header {
        Some(CellNames::Column)
    } else {
        place.cell.names_row.then_some(CellNames::Row)
    };
    let kind = TagKind::TableCell {
        names,
        column_span: place.columns,
        row_span: place.rows,
    };
    builder.add_tag(kind, row_tag)
}

fn add_cell<'a>(
    table: &Table,
    cell: &'a Cell,
    builder: &mut TreeBuilder<'a, '_, '_>,
    around: Around<'a, '_>,
) -> Result<NodeId, LayoutError> {
    let padding = cell.padding.unwrap_or(table.cell_padding);
    require_valid_edges("cell padding", padding)?;
    let mut style = container_style(&cell.content)?;
    style.padding = padding_of(padding);
    builder.add_container(&cell.content, style, around)
}

fn padding_of(edges: Edges) -> taffy::Rect<LengthPercentage> {
    taffy::Rect {
        left: LengthPercentage::length(edges.left.points()),
        right: LengthPercentage::length(edges.right.points()),
        top: LengthPercentage::length(edges.top.points()),
        bottom: LengthPercentage::length(edges.bottom.points()),
    }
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

fn cell_width(
    tree: &mut Tree<'_>,
    node: NodeId,
    width: AvailableSpace,
) -> Result<f32, LayoutError> {
    let available = taffy::Size {
        width,
        height: AvailableSpace::MaxContent,
    };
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
            free / widest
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
    for &index in automatic {
        let column = &columns[index];
        widths[index] = if free >= narrowest {
            let part = (free - narrowest) / (widest - narrowest);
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
