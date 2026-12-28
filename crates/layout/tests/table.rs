#![allow(clippy::unwrap_used)]

use document::{
    Cell, Color, Column, Component, Container, Document, Edges, PageSize, Paragraph, Row, Section,
    Table, TextAlign, VerticalAlign, pt,
};
use layout::{CellNames, Layout, Page, PaintItem, PaintedText, TagKind, layout};
use text::{FontFamily, Fonts};

const LINE: f32 = 10.0;
const MARGIN: f32 = 10.0;
/// The content area is 200 points wide and 100 points tall.
const WIDTH: f32 = 200.0;
const HEIGHT: f32 = 100.0;

fn arrange(table: Table) -> Layout {
    arrange_any(table.cell_padding(Edges::ZERO))
}

fn arrange_any(component: impl Into<Component>) -> Layout {
    let family = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    let size = PageSize::new(pt(WIDTH + 2.0 * MARGIN), pt(HEIGHT + 2.0 * MARGIN));
    let section = Section::new(size).margin(pt(MARGIN)).child(component);
    layout(
        &Document::new().section(section),
        &Fonts::new().family(family),
    )
    .unwrap()
}

fn text(content: &str) -> Paragraph {
    Paragraph::new(content).size(pt(LINE)).line_height(1.0)
}

fn block(width: f32, height: f32) -> Cell {
    Cell::from(
        Container::new().child(
            Container::new()
                .width(pt(width))
                .height(pt(height))
                .background(Color::BLACK),
        ),
    )
}

fn texts(page: &Page) -> Vec<&PaintedText> {
    page.items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

fn words(page: &Page) -> Vec<&str> {
    texts(page).iter().map(|text| &*text.text).collect()
}

/// Boxes as x, y, width and height, measured from the content area.
fn boxes(page: &Page) -> Vec<[f32; 4]> {
    page.items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted.rect),
            _ => None,
        })
        .map(|rect| [rect.x - MARGIN, rect.y - MARGIN, rect.width, rect.height])
        .collect()
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    let is_equal = actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(left, right)| (left - right).abs() < 0.05);
    assert!(is_equal, "{actual:?} is not {expected:?}");
}

/// The left edge of each cell in a table with one row, found by its background.
fn column_starts(columns: &[Column], widths: &[f32]) -> Vec<f32> {
    let table = columns
        .iter()
        .fold(Table::new(), |table, column| table.column(*column))
        .row(Row::new(widths.iter().map(|&width| block(width, 5.0))));
    boxes(&arrange(table).pages[0])
        .iter()
        .map(|found| found[0])
        .collect()
}

#[test]
fn columns_follow_their_widths() {
    let fixed = [
        Column::fixed(pt(30.0)),
        Column::percent(25.0),
        Column::share(1.0),
    ];
    assert_close(&column_starts(&fixed, &[5.0; 3]), &[0.0, 30.0, 80.0]);

    let shares = [
        Column::share(1.0),
        Column::share(3.0),
        Column::fixed(pt(40.0)),
    ];
    assert_close(&column_starts(&shares, &[5.0; 3]), &[0.0, 40.0, 160.0]);
}

#[test]
fn automatic_columns_follow_their_content() {
    assert_close(&column_starts(&[], &[30.0, 90.0]), &[0.0, 50.0]);

    let with_share = [Column::auto(), Column::share(1.0), Column::auto()];
    assert_close(
        &column_starts(&with_share, &[30.0, 5.0, 40.0]),
        &[0.0, 30.0, 160.0],
    );
}

#[test]
fn columns_keep_a_width_that_only_rounding_makes_too_wide() {
    let table = Table::new().cell_padding(Edges::ZERO).row([
        block(5.9, 5.0),
        block(12.2, 5.0),
        block(12.9, 5.0),
    ]);
    let narrow = Container::new().padding(pt(3.3)).child(table);
    let layout = arrange_any(Container::row().child(narrow));
    let starts: Vec<f32> = boxes(&layout.pages[0])
        .iter()
        .map(|found| found[0])
        .collect();
    assert_close(&starts, &[3.3, 9.2, 21.4]);
    assert_eq!(layout.problems, []);
}

#[test]
fn long_text_wraps_and_short_text_keeps_its_line() {
    let long = "a much longer text that cannot fit on one line of the table in any way at all";
    let layout = arrange(Table::new().row([text("Short one"), text(long)]));
    let found = texts(&layout.pages[0]);
    assert_eq!(found[0].runs.len(), 1);
    assert!(found[1].runs.len() > 2);
    assert_eq!(layout.problems, []);
}

#[test]
fn a_row_is_as_tall_as_its_tallest_cell() {
    let table = Table::new()
        .row([block(5.0, 10.0), block(5.0, 30.0)])
        .row([block(5.0, 10.0)]);
    let found = boxes(&arrange(table).pages[0]);
    assert_close(&[found[2][1]], &[30.0]);
}

#[test]
fn cells_can_be_aligned() {
    let table = Table::new().vertical_align(VerticalAlign::Middle).row([
        block(5.0, 30.0),
        block(5.0, 10.0),
        block(5.0, 10.0).vertical_align(VerticalAlign::Bottom),
    ]);
    let found = boxes(&arrange(table).pages[0]);
    assert_close(&[found[0][1], found[1][1], found[2][1]], &[0.0, 10.0, 20.0]);
}

#[test]
fn columns_set_the_alignment_of_text() {
    let table = Table::new()
        .column(Column::fixed(pt(100.0)).align(TextAlign::Right))
        .column(Column::fixed(pt(100.0)))
        .row([text("one"), text("two")])
        .row([text("one").align(TextAlign::Left), text("two")]);
    let layout = arrange(table);
    let starts: Vec<f32> = texts(&layout.pages[0])
        .iter()
        .map(|text| text.runs[0].x - MARGIN)
        .collect();
    assert!(starts[0] > 70.0, "{starts:?}");
    assert_close(&starts[1..], &[100.0, 0.0, 100.0]);
}

#[test]
fn cells_can_span_columns_and_rows() {
    let table = Table::new()
        .column(Column::fixed(pt(50.0)))
        .column(Column::fixed(pt(60.0)))
        .column(Column::fixed(pt(70.0)))
        .row(
            Row::new([Cell::default().row_span(2).background(Color::BLACK)])
                .cell(block(5.0, 15.0).column_span(2)),
        )
        .row([block(5.0, 20.0), block(5.0, 20.0)]);
    let found = boxes(&arrange(table).pages[0]);
    assert_close(&found[0], &[0.0, 0.0, 50.0, 35.0]);
    assert_close(&found[2][..2], &[50.0, 15.0]);
    assert_close(&found[3][..2], &[110.0, 15.0]);
}

#[test]
fn a_cell_cannot_span_more_columns_than_the_table_has() {
    let table_with = |span| {
        Table::new()
            .row(Row::new([block(5.0, 5.0).column_span(span)]))
            .row(Row::new([block(20.0, 5.0)]).cell(block(30.0, 5.0)))
    };
    let expected = arrange(table_with(2));
    assert_eq!(arrange(table_with(60_000)), expected);
    assert_eq!(arrange(table_with(usize::MAX)), expected);
}

#[test]
fn a_wide_cell_widens_the_columns_it_spans() {
    let table = Table::new()
        .column(Column::auto())
        .column(Column::auto())
        .column(Column::share(1.0))
        .row(Row::new([block(100.0, 5.0).column_span(2)]).cell(block(5.0, 5.0)))
        .row([block(10.0, 5.0), block(10.0, 5.0)]);
    let starts: Vec<f32> = boxes(&arrange(table).pages[0])
        .iter()
        .map(|found| found[0])
        .collect();
    assert_close(&starts, &[0.0, 100.0, 0.0, 50.0]);
}

#[test]
fn the_header_repeats_on_every_page() {
    let table = (1..=20).fold(Table::new().header([text("Head")]), |table, number| {
        table.row([text(&number.to_string())])
    });
    let layout = arrange(table);
    let counts: Vec<usize> = layout.pages.iter().map(|page| words(page).len()).collect();
    assert_eq!(counts, [10, 10, 3]);
    let body: Vec<&str> = layout
        .pages
        .iter()
        .flat_map(|page| words(page).split_off(1))
        .collect();
    assert!(
        body.iter()
            .zip(1..)
            .all(|(word, number)| *word == number.to_string())
    );
    assert!(layout.pages.iter().all(|page| words(page)[0] == "Head"));

    let is_read = |page: &Page| texts(page)[0].tag.is_some();
    let read: Vec<bool> = layout.pages.iter().map(is_read).collect();
    assert_eq!(
        read,
        [true, false, false],
        "screen readers read the header once"
    );
}

#[test]
fn rows_are_not_split() {
    let table = (0..5).fold(Table::new(), |table, _| table.row([block(5.0, 40.0)]));
    let tops: Vec<Vec<f32>> = arrange(table)
        .pages
        .iter()
        .map(|page| boxes(page).iter().map(|found| found[1]).collect())
        .collect();
    assert_eq!(tops, [vec![0.0, 40.0], vec![0.0, 40.0], vec![0.0]]);
}

#[test]
fn rows_joined_by_a_cell_stay_together() {
    let joined = Row::new([Cell::default().row_span(2)]).cell(block(5.0, 30.0));
    let table = Table::new()
        .row([block(5.0, 50.0)])
        .row(joined)
        .row([block(5.0, 30.0)]);
    let pages = arrange(table).pages;
    assert_eq!(boxes(&pages[0]).len(), 1);
    assert_eq!(boxes(&pages[1]).len(), 2);
}

#[test]
fn a_header_larger_than_a_page_continues_on_the_next() {
    let lines = (0..15).fold(Container::new(), |lines, _| lines.child(text("line")));
    let table = Table::new().header([lines]).row([text("body")]);
    let layout = arrange(table);
    let counts: Vec<usize> = layout.pages.iter().map(|page| words(page).len()).collect();
    assert_eq!(counts, [10, 6]);
}

#[test]
fn a_cell_can_have_its_own_padding() {
    let place = |cell: Cell| {
        let row = Row::new([cell]);
        boxes(&arrange(Table::new().row(row)).pages[0])[0]
    };
    let styled = Cell::from(
        Container::new()
            .padding(pt(3.0))
            .child(block(5.0, 5.0).content),
    );
    assert_close(&place(styled.clone())[..2], &[3.0, 3.0]);
    assert_close(&place(styled.padding(pt(7.0)))[..2], &[7.0, 7.0]);
}

#[test]
fn a_table_without_room_has_no_width() {
    let inner = Table::new().column(Column::share(1.0)).padding(pt(5.0));
    let table = Table::new()
        .column(Column::fixed(pt(0.0)))
        .row([Cell::from(Container::new().child(inner))]);
    assert_eq!(arrange(table).pages.len(), 1);
}

#[test]
fn joined_rows_taller_than_a_page_keep_their_places() {
    let joined = Row::new([block(5.0, 250.0).row_span(2)]).cell(block(5.0, 30.0));
    let table = Table::new()
        .row(joined)
        .row(Row::default().background(Color::BLACK))
        .row(Row::new([block(5.0, 20.0)]).background(Color::BLACK));
    let layout = arrange(table);
    let last = boxes(layout.pages.last().unwrap());
    assert_eq!(layout.pages.len(), 3);
    assert_close(&last[last.len() - 1], &[0.0, 50.0, 5.0, 20.0]);
}

#[test]
fn a_row_taller_than_a_page_continues_on_the_next() {
    let lines = vec!["line"; 25].join("\n");
    let table = Table::new()
        .row([text("before")])
        .row([text(&lines)])
        .row([text("after")]);
    let layout = arrange(table);
    let counts: Vec<usize> = layout
        .pages
        .iter()
        .map(|page| texts(page).iter().map(|text| text.runs.len()).sum())
        .collect();
    assert_eq!(counts, [10, 10, 7]);
    assert_eq!(words(&layout.pages[2]).last(), Some(&"after"));
}

#[test]
fn a_header_is_not_left_alone() {
    let table = Table::new()
        .header([text("Head")])
        .row([block(5.0, 30.0)])
        .margin(Edges::new(pt(70.0), pt(0.0), pt(0.0), pt(0.0)));
    let pages = arrange(table).pages;
    assert_eq!(words(&pages[0]), Vec::<&str>::new());
    assert_eq!(words(&pages[1]), ["Head"]);
}

#[test]
fn lines_are_drawn_between_cells_only() {
    let table = Table::new()
        .column(Column::fixed(pt(50.0)))
        .column(Column::fixed(pt(50.0)))
        .grid_lines(pt(2.0), Color::BLACK)
        .row([text("a"), text("b")])
        .row([text("c"), text("d")]);
    let found = boxes(&arrange(table).pages[0]);
    assert_eq!(found.len(), 4);
    assert_close(&found[0], &[49.0, 0.0, 2.0, 10.0]);
    assert_close(&found[1], &[0.0, 9.0, 50.0, 2.0]);
}

#[test]
fn stripes_color_every_second_row() {
    let table = (0..5).fold(Table::new().stripes(Color::BLACK), |table, _| {
        table.row([text("row")])
    });
    let tops: Vec<f32> = boxes(&arrange(table).pages[0])
        .iter()
        .map(|found| found[1])
        .collect();
    assert_close(&tops, &[10.0, 30.0]);
}

#[test]
fn every_row_has_a_tag_for_each_column() {
    let table = Table::new()
        .header([text("Name"), text("Value"), text("Note")])
        .row(Row::new([Cell::from("Total").names_row()]).cell(text("1")));
    let layout = arrange(table);
    let cells: Vec<&TagKind> = layout
        .tags
        .iter()
        .map(|(_, tag)| &tag.kind)
        .filter(|kind| matches!(kind, TagKind::TableCell { .. }))
        .collect();
    let names = |kind: &TagKind| match kind {
        TagKind::TableCell { names, .. } => *names,
        _ => None,
    };
    assert_eq!(cells.len(), 6);
    assert_eq!(names(cells[0]), Some(CellNames::Column));
    assert_eq!(names(cells[3]), Some(CellNames::Row));
    assert_eq!(names(cells[5]), None);
}

#[test]
fn a_table_has_one_header_and_one_body() {
    let table = Table::new()
        .header([text("Name")])
        .header([text("Unit")])
        .row([text("a")])
        .row([text("b")]);
    let kinds: Vec<TagKind> = arrange(table)
        .tags
        .iter()
        .map(|(_, tag)| tag.kind.clone())
        .collect();
    let count = |wanted: &TagKind| kinds.iter().filter(|kind| *kind == wanted).count();
    assert_eq!(count(&TagKind::TableHeader), 1);
    assert_eq!(count(&TagKind::TableBody), 1);
    assert_eq!(count(&TagKind::TableRow), 4);
}

#[test]
fn an_empty_table_is_not_a_problem() {
    let layout = arrange(Table::new());
    assert_eq!(layout.pages[0].items, []);
    assert_eq!(
        arrange(Table::new().header([text("Only head")]))
            .pages
            .len(),
        1
    );
}

#[test]
fn a_table_that_is_too_wide_is_reported() {
    let table = Table::new()
        .id("prices")
        .column(Column::fixed(pt(250.0)))
        .row([text("a")]);
    let problems = arrange(table).problems;
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].element.as_deref(), Some("prices"));
}
