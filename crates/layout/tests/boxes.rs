#![allow(clippy::unwrap_used)]

use document::{Color, Container, Corners, Document, PageSize, Section, percent, pt};
use layout::{LayoutError, PaintItem, PaintedBorder, PaintedBox, Radii, Rect, layout};
use text::Fonts;

const RED: Color = Color::rgb(255, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 255);

fn try_boxes(children: Vec<Container>) -> Result<Vec<PaintedBox>, LayoutError> {
    let section = children.into_iter().fold(
        Section::new(PageSize::new(pt(220.0), pt(320.0))).margin(pt(10.0)),
        Section::child,
    );
    let pages = layout(&Document::new().section(section), &Fonts::new())?.pages;
    Ok(pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(*painted),
            _ => None,
        })
        .collect())
}

fn boxes(children: Vec<Container>) -> Vec<PaintedBox> {
    try_boxes(children).unwrap()
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn boxes_stack_from_top_to_bottom() {
    let painted = boxes(vec![
        Container::new().height(pt(30.0)).background(RED),
        Container::new()
            .width(pt(50.0))
            .height(pt(40.0))
            .background(BLUE),
    ]);

    assert_eq!(painted[0].rect, rect(10.0, 10.0, 200.0, 30.0));
    assert_eq!(painted[1].rect, rect(10.0, 40.0, 50.0, 40.0));
}

#[test]
fn a_child_starts_inside_the_border_and_is_painted_after_its_parent() {
    let painted = boxes(vec![
        Container::new()
            .border(pt(5.0), BLUE)
            .child(Container::new().height(pt(20.0)).background(RED)),
    ]);

    assert_eq!(painted[0].rect, rect(10.0, 10.0, 200.0, 30.0));
    assert_eq!(
        painted[0].border,
        Some(PaintedBorder {
            width: 5.0,
            color: BLUE
        })
    );
    assert_eq!(painted[1].rect, rect(15.0, 15.0, 190.0, 20.0));
}

#[test]
fn width_and_height_include_the_border() {
    let painted = boxes(vec![
        Container::new()
            .width(pt(100.0))
            .height(pt(60.0))
            .border(pt(5.0), RED),
    ]);
    assert_eq!(painted[0].rect, rect(10.0, 10.0, 100.0, 60.0));
}

#[test]
fn boxes_with_nothing_to_see_are_not_painted() {
    let painted = boxes(vec![
        Container::new().height(pt(10.0)),
        Container::new()
            .height(pt(10.0))
            .background(Color::TRANSPARENT),
        Container::new().height(pt(10.0)).border(pt(0.0), RED),
        Container::new().background(RED),
    ]);
    assert_eq!(painted, []);
}

#[test]
fn large_radii_shrink_to_fit() {
    let painted = boxes(vec![
        Container::new()
            .width(pt(100.0))
            .height(pt(40.0))
            .background(RED)
            .radius(pt(500.0)),
    ]);
    let expected = Radii {
        top_left: 20.0,
        top_right: 20.0,
        bottom_right: 20.0,
        bottom_left: 20.0,
    };
    assert_eq!(painted[0].radii, expected);
}

#[test]
fn radii_that_fit_are_kept() {
    let painted = boxes(vec![
        Container::new()
            .height(pt(40.0))
            .background(RED)
            .radius(Corners::new(pt(1.0), pt(2.0), pt(3.0), pt(4.0))),
    ]);
    let expected = Radii {
        top_left: 1.0,
        top_right: 2.0,
        bottom_right: 3.0,
        bottom_left: 4.0,
    };
    assert_eq!(painted[0].radii, expected);
}

#[test]
fn invalid_lengths_are_rejected() {
    let cases = [
        ("width", Container::new().width(pt(-1.0))),
        ("height", Container::new().height(pt(f32::NAN))),
        ("border width", Container::new().border(pt(-2.0), RED)),
        ("corner radius", Container::new().radius(pt(f32::INFINITY))),
        ("margin", Container::new().margin(pt(f32::NAN))),
        ("position", Container::new().top(percent(f32::INFINITY))),
    ];
    for (expected, container) in cases {
        let nested = Container::new().child(container);
        assert!(
            matches!(
                try_boxes(vec![nested]),
                Err(LayoutError::InvalidLength { property, .. }) if property == expected
            ),
            "{expected} was accepted"
        );
    }
}
