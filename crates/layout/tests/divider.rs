#![allow(clippy::unwrap_used)]

use document::{
    Color, Container, Divider, Document, LinePattern, PageSize, Paragraph, Section, mm, pt,
};
use layout::{Layout, PaintItem, PaintedBox, PaintedDashes, layout};
use text::{FontFamily, Fonts};

const MARGIN: f32 = 10.0;
const WIDTH: f32 = 200.0;
const TOLERANCE: f32 = 0.01;

fn arrange(section: Section) -> Layout {
    let inter = FontFamily::new("Inter", fonts::INTER.regular).unwrap();
    let document = Document::new().section(section);
    layout(&document, &Fonts::new().family(inter)).unwrap()
}

fn section() -> Section {
    Section::new(PageSize::new(pt(WIDTH + 2.0 * MARGIN), pt(120.0))).margin(pt(MARGIN))
}

fn lines(layout: &Layout, page: usize) -> Vec<&PaintedBox> {
    let items = layout.pages[page].items.iter();
    items
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted),
            _ => None,
        })
        .collect()
}

fn dashes(layout: &Layout, page: usize) -> Vec<&PaintedDashes> {
    let items = layout.pages[page].items.iter();
    items
        .filter_map(|item| match item {
            PaintItem::Dashes(painted) => Some(painted),
            _ => None,
        })
        .collect()
}

#[test]
fn a_divider_is_as_wide_as_the_box_around_it() {
    let layout = arrange(section().child(Divider::new().thickness(pt(3.0))));
    let rect = lines(&layout, 0)[0].rect;
    assert!((rect.x - MARGIN).abs() < TOLERANCE);
    assert!((rect.width - WIDTH).abs() < TOLERANCE);
    assert!((rect.height - 3.0).abs() < TOLERANCE);
}

#[test]
fn a_vertical_divider_is_as_tall_as_the_row() {
    let row = Container::row()
        .child(Container::new().height(pt(40.0)))
        .child(Divider::vertical())
        .child(Container::new().height(pt(15.0)));
    let layout = arrange(section().child(row));
    let rect = lines(&layout, 0)[0].rect;
    assert!((rect.height - 40.0).abs() < TOLERANCE);
    assert!((rect.width - 1.0).abs() < TOLERANCE);
}

#[test]
fn a_divider_in_a_crowded_row_keeps_its_thickness() {
    let row = Container::row()
        .child(Container::new().width(pt(300.0)))
        .child(Divider::vertical().thickness(pt(2.0)))
        .child(Container::new().width(pt(300.0)).height(pt(5.0)));
    let layout = arrange(section().child(row));
    assert!((lines(&layout, 0)[0].rect.width - 2.0).abs() < TOLERANCE);
}

#[test]
fn a_line_is_in_the_middle_of_a_larger_box() {
    let layout = arrange(section().child(Divider::new().height(pt(21.0))));
    assert!((lines(&layout, 0)[0].rect.y - MARGIN - 10.0).abs() < TOLERANCE);
}

#[test]
fn dashes_fill_the_whole_line() {
    for pattern in [LinePattern::Dashed, LinePattern::Dotted] {
        let layout = arrange(section().child(Divider::new().pattern(pattern)));
        let painted = dashes(&layout, 0)[0];
        let count = (WIDTH + painted.gap) / (painted.dash + painted.gap);
        assert!((count - count.round()).abs() < TOLERANCE);
        assert_eq!(painted.is_round, pattern == LinePattern::Dotted);
    }
}

#[test]
fn a_vertical_divider_continues_on_the_next_page() {
    let row = Container::row()
        .child(Paragraph::new("line\n".repeat(12)))
        .child(Divider::vertical())
        .child(Divider::vertical().pattern(LinePattern::Dashed));
    let layout = arrange(section().child(row));
    assert!(layout.pages.len() > 1);
    for page in 0..layout.pages.len() {
        assert_eq!(lines(&layout, page).len(), 1);
        assert_eq!(dashes(&layout, page).len(), 1);
        assert!(dashes(&layout, page)[0].rect.y >= MARGIN - TOLERANCE);
    }
}

#[test]
fn an_invisible_divider_only_takes_space() {
    let section = section()
        .child(Divider::new().color(Color::TRANSPARENT))
        .child(Divider::new().thickness(mm(0.0)));
    assert_eq!(arrange(section).pages[0].items, []);
}
