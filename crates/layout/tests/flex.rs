#![allow(clippy::unwrap_used)]

use document::{
    Align, Color, Container, Dimension, Document, Edges, FlexDirection, Justify, PageSize,
    Paragraph, Position, Section, percent, pt,
};
use layout::{PaintItem, layout};
use text::{FontFamily, Fonts};

/// Paints the boxes on a content area of 200 by 300 points and returns their
/// place in it as x, y, width and height.
fn rects(section: Section) -> Vec<[f32; 4]> {
    let fonts = Fonts::new().family(FontFamily::new("Inter", fonts::INTER.regular).unwrap());
    let pages = layout(&Document::new().section(section), &fonts)
        .unwrap()
        .pages;
    pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted.rect),
            PaintItem::Text(_) | PaintItem::Image(_) | PaintItem::Rotated(_) => None,
        })
        .map(|rect| [rect.x - 10.0, rect.y - 10.0, rect.width, rect.height])
        .collect()
}

fn page() -> Section {
    Section::new(PageSize::new(pt(220.0), pt(320.0))).margin(pt(10.0))
}

fn block() -> Container {
    Container::new().background(Color::BLACK)
}

fn square() -> Container {
    block().width(pt(20.0)).height(pt(20.0))
}

fn assert_rects(section: Section, expected: &[[f32; 4]]) {
    let actual = rects(section);
    let is_equal = actual.len() == expected.len()
        && actual
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .all(|(left, right)| (left - right).abs() < 0.05);
    assert!(is_equal, "{actual:?}\nis not\n{expected:?}");
}

#[test]
fn padding_and_margin_make_room() {
    let inner = block().height(pt(10.0));
    let outer = block()
        .margin(Edges::new(pt(5.0), pt(6.0), pt(7.0), pt(8.0)))
        .padding(Edges::new(pt(1.0), pt(2.0), pt(3.0), pt(4.0)))
        .child(inner);
    assert_rects(
        page().child(outer).child(square()),
        &[
            [8.0, 5.0, 186.0, 14.0],
            [12.0, 6.0, 180.0, 10.0],
            [0.0, 26.0, 20.0, 20.0],
        ],
    );
}

#[test]
fn margins_between_blocks_overlap_as_in_css() {
    assert_rects(
        page()
            .child(square().margin(pt(10.0)))
            .child(square().margin(pt(15.0))),
        &[[10.0, 10.0, 20.0, 20.0], [15.0, 45.0, 20.0, 20.0]],
    );
}

#[test]
fn automatic_margins_center_a_block() {
    let centered = square().margin(Edges::symmetric(Dimension::ZERO, Dimension::Auto));
    assert_rects(page().child(centered), &[[90.0, 0.0, 20.0, 20.0]]);
}

#[test]
fn percentages_refer_to_the_surrounding_box() {
    let inner = block().width(percent(50.0)).height(pt(10.0));
    let outer = Container::new().width(percent(50.0)).child(inner);
    assert_rects(page().child(outer), &[[0.0, 0.0, 50.0, 10.0]]);
}

#[test]
fn sizes_stay_within_their_limits() {
    assert_rects(
        page().child(
            block()
                .max_width(pt(80.0))
                .min_height(pt(30.0))
                .child(Container::new().height(pt(5.0))),
        ),
        &[[0.0, 0.0, 80.0, 30.0]],
    );
}

#[test]
fn free_space_in_a_row_is_shared_by_growth() {
    let row = Container::row()
        .gap(pt(10.0))
        .child(square())
        .child(block().height(pt(20.0)).grow(1.0))
        .child(block().height(pt(20.0)).grow(3.0));
    assert_rects(
        page().child(row),
        &[
            [0.0, 0.0, 20.0, 20.0],
            [30.0, 0.0, 40.0, 20.0],
            [80.0, 0.0, 120.0, 20.0],
        ],
    );
}

#[test]
fn children_are_placed_along_the_row() {
    let first_and_last = |justify| {
        let row = Container::row()
            .justify(justify)
            .child(square())
            .child(square());
        let rects = rects(page().child(row));
        [rects[0][0], rects[1][0]]
    };
    let assert_places = |justify, expected: [f32; 2]| {
        let actual = first_and_last(justify);
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(left, right)| (left - right).abs() < 0.05),
            "{justify:?}: {actual:?}"
        );
    };
    assert_places(Justify::Start, [0.0, 20.0]);
    assert_places(Justify::Center, [80.0, 100.0]);
    assert_places(Justify::End, [160.0, 180.0]);
    assert_places(Justify::SpaceBetween, [0.0, 180.0]);
    assert_places(Justify::SpaceAround, [40.0, 140.0]);
    assert_places(Justify::SpaceEvenly, [53.33, 126.67]);
}

#[test]
fn children_are_placed_across_the_row() {
    let tall = square().height(pt(50.0));
    let row = Container::row()
        .align(Align::Center)
        .child(tall)
        .child(square())
        .child(square().align_self(Align::End))
        .child(block().width(pt(20.0)).align_self(Align::Stretch));
    assert_rects(
        page().child(row),
        &[
            [0.0, 0.0, 20.0, 50.0],
            [20.0, 15.0, 20.0, 20.0],
            [40.0, 30.0, 20.0, 20.0],
            [60.0, 0.0, 20.0, 50.0],
        ],
    );
}

#[test]
fn text_of_different_sizes_shares_a_baseline() {
    let row = Container::row()
        .align(Align::Baseline)
        .child(Paragraph::new("Large").size(pt(30.0)))
        .child(Paragraph::new("small").size(pt(10.0)).padding(pt(3.0)));
    let fonts = Fonts::new().family(FontFamily::new("Inter", fonts::INTER.regular).unwrap());
    let pages = layout(&Document::new().section(page().child(row)), &fonts)
        .unwrap()
        .pages;
    let baselines: Vec<f32> = pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Text(text) => Some(text.runs[0].baseline),
            PaintItem::Box(_) | PaintItem::Image(_) | PaintItem::Rotated(_) => None,
        })
        .collect();
    assert!((baselines[0] - baselines[1]).abs() < 0.05, "{baselines:?}");
}

#[test]
fn a_full_row_wraps_when_it_may() {
    let wide = || block().width(pt(90.0)).height(pt(20.0));
    let row = Container::row()
        .wrap(true)
        .gap(pt(10.0))
        .child(wide())
        .child(wide())
        .child(wide());
    assert_rects(
        page().child(row),
        &[
            [0.0, 0.0, 90.0, 20.0],
            [100.0, 0.0, 90.0, 20.0],
            [0.0, 30.0, 90.0, 20.0],
        ],
    );
}

#[test]
fn directions_can_be_reversed() {
    let row = Container::row()
        .direction(FlexDirection::RowReverse)
        .child(square())
        .child(square().width(pt(30.0)));
    assert_rects(
        page().child(row),
        &[[180.0, 0.0, 20.0, 20.0], [150.0, 0.0, 30.0, 20.0]],
    );
}

#[test]
fn a_column_shares_its_height() {
    let column = Container::column()
        .height(pt(100.0))
        .child(square())
        .child(block().grow(1.0));
    assert_rects(
        page().child(column),
        &[[0.0, 0.0, 20.0, 20.0], [0.0, 20.0, 200.0, 80.0]],
    );
}

#[test]
fn relative_blocks_move_without_affecting_others() {
    let moved = square()
        .position(Position::Relative)
        .top(pt(5.0))
        .left(pt(7.0));
    assert_rects(
        page().child(moved).child(square()),
        &[[7.0, 5.0, 20.0, 20.0], [0.0, 20.0, 20.0, 20.0]],
    );
}

#[test]
fn absolute_blocks_are_placed_in_the_nearest_positioned_block() {
    let corner = || {
        square()
            .position(Position::Absolute)
            .right(pt(4.0))
            .bottom(pt(6.0))
    };
    let positioned = block()
        .position(Position::Relative)
        .height(pt(100.0))
        .child(Container::new().child(corner()));
    assert_rects(
        page().child(positioned).child(corner()),
        &[
            [0.0, 0.0, 200.0, 100.0],
            [176.0, 74.0, 20.0, 20.0],
            [176.0, 274.0, 20.0, 20.0],
        ],
    );
}

#[test]
fn text_wraps_in_the_width_that_its_row_leaves() {
    let row = Container::row()
        .child(block().width(pt(120.0)).height(pt(5.0)).shrink(0.0))
        .child(block().child(Paragraph::new("words that need several lines here")));
    let text_box = rects(page().child(row))[1];
    assert!(text_box[2] <= 80.05, "{text_box:?}");
    assert!(text_box[3] > 25.0, "{text_box:?}");
}
