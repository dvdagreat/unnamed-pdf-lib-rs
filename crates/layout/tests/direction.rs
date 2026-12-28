//! Compares documents that read from right to left with their mirror image.
#![allow(clippy::unwrap_used)]

use document::{
    Align, Cell, Color, Column, Component, Container, Document, Edges, Justify, Length, List,
    ListItem, PageSize, Paragraph, Position, ReadingDirection, Row, Section, Table, TextAlign,
    TextStyle, pt,
};
use layout::{Layout, PaintItem, layout};
use text::{FontFamily, Fonts};

const WIDTH: f32 = 200.0;

fn arrange(component: impl Into<Component>, direction: ReadingDirection) -> Layout {
    let family = FontFamily::new("Inter", fonts::INTER.regular).unwrap();
    let section = Section::new(PageSize::new(pt(WIDTH), pt(100.0))).child(component);
    let document = Document::new()
        .reading_direction(direction)
        .text_style(TextStyle {
            size: Some(pt(10.0)),
            ..TextStyle::default()
        })
        .section(section);
    layout(&document, &Fonts::new().family(family)).unwrap()
}

fn boxes(component: impl Into<Component>, direction: ReadingDirection) -> Vec<[i32; 4]> {
    let layout = arrange(component, direction);
    let mut boxes: Vec<[i32; 4]> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted.rect),
            _ => None,
        })
        .map(|rect| {
            let x = match direction {
                ReadingDirection::LeftToRight => rect.x,
                ReadingDirection::RightToLeft => WIDTH - rect.x - rect.width,
            };
            [x, rect.y, rect.width, rect.height].map(hundredths)
        })
        .collect();
    boxes.sort_unstable();
    boxes
}

#[allow(clippy::cast_possible_truncation)]
fn hundredths(points: f32) -> i32 {
    (points * 100.0).round() as i32
}

fn assert_mirrored(component: impl Into<Component>) {
    let component = component.into();
    let expected = boxes(component.clone(), ReadingDirection::LeftToRight);
    assert_ne!(expected, Vec::<[i32; 4]>::new());
    assert_eq!(boxes(component, ReadingDirection::RightToLeft), expected);
}

fn block(width: f32, height: f32) -> Container {
    Container::new()
        .width(pt(width))
        .height(pt(height))
        .background(Color::BLACK)
}

fn starts(text: &str, align: TextAlign, direction: ReadingDirection) -> f32 {
    let layout = arrange(Paragraph::new(text).align(align), direction);
    layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            PaintItem::Text(text) => text.runs.first().map(|run| run.x),
            _ => None,
        })
        .unwrap()
}

#[test]
fn rows_start_on_the_right() {
    for justify in [Justify::Start, Justify::End, Justify::SpaceBetween] {
        let row = [30.0, 50.0, 20.0]
            .into_iter()
            .fold(Container::row(), |row, width| row.child(block(width, 10.0)));
        assert_mirrored(row.gap(pt(5.0)).justify(justify));
    }
}

#[test]
fn boxes_with_a_width_are_on_the_right() {
    assert_mirrored(Container::new().child(block(60.0, 10.0)));
    for align in [Align::Start, Align::Center, Align::End] {
        assert_mirrored(Container::column().align(align).child(block(60.0, 10.0)));
    }
}

#[test]
fn columns_of_tables_start_on_the_right() {
    let cell = || Cell::from(block(12.0, 10.0));
    let table = Table::new()
        .column(Column::share(1.0))
        .column(Column::fixed(pt(30.0)))
        .column(Column::fixed(pt(70.0)))
        .cell_padding(Edges::all(pt(3.0)))
        .stripes(Color::rgb(200, 200, 200))
        .header(Row::default().cell(cell().column_span(2)).cell(cell()))
        .row(Row::default().cell(cell()).cell(cell()).cell(cell()))
        .row(Row::default().cell(cell()).cell(cell().column_span(2)));
    assert_mirrored(table.clone().grid_lines(pt(1.0), Color::BLACK));

    let joined = Row::default().cell(cell().row_span(2)).cell(cell());
    let table = table.row(joined).row(Row::default().cell(cell()));
    assert_mirrored(table);
}

#[test]
fn a_narrow_table_is_on_the_right() {
    let table = Table::new()
        .column(Column::fixed(pt(30.0)))
        .column(Column::fixed(pt(40.0)))
        .row(
            Row::default()
                .cell(block(12.0, 10.0))
                .cell(block(12.0, 10.0)),
        );
    assert_mirrored(table);
}

#[test]
fn bullets_are_on_the_right() {
    let items = [40.0, 50.0].map(|width| ListItem::new(block(width, 10.0)));
    assert_mirrored(List::new(items));
}

#[test]
fn left_and_right_stay_as_they_are() {
    let fixed = |set: fn(Container, Length) -> Container| {
        let child = set(block(20.0, 10.0).position(Position::Absolute), pt(15.0));
        let parent = Container::new().height(pt(50.0)).child(child);
        let [found] = boxes(parent, ReadingDirection::RightToLeft)[..] else {
            panic!("there is one box");
        };
        found[0]
    };
    let distance_from_the_right = [fixed(Container::left), fixed(Container::right)];
    assert_eq!(distance_from_the_right, [16500, 1500]);
}

#[test]
fn numbers_start_on_the_right() {
    use ReadingDirection::{LeftToRight, RightToLeft};
    assert!(starts("12", TextAlign::Start, LeftToRight) < 1.0);
    assert!(starts("12", TextAlign::Start, RightToLeft) > WIDTH - 20.0);
    assert!(starts("12", TextAlign::End, RightToLeft) < 1.0);
    assert!(starts("12", TextAlign::Left, RightToLeft) < 1.0);
}
