use document::{Color, Document, Edges, PageSize, Section, pt};
use layout::{LayoutError, Rect, layout};
use text::Fonts;

const PAGE: PageSize = PageSize::new(pt(200.0), pt(100.0));

fn layout_one(section: Section) -> Result<layout::Page, LayoutError> {
    layout(&Document::new().section(section), &Fonts::new())
        .map(|mut layout| layout.pages.remove(0))
}

#[test]
fn margin_and_padding_shrink_the_content_area() {
    let page = layout_one(Section::new(PAGE).margin(pt(10.0)).padding(Edges::new(
        pt(1.0),
        pt(2.0),
        pt(3.0),
        pt(4.0),
    )))
    .unwrap();

    assert_eq!(
        page.content,
        Rect {
            x: 14.0,
            y: 11.0,
            width: 174.0,
            height: 76.0
        }
    );
}

#[test]
fn each_section_becomes_a_page() {
    let document = Document::new()
        .section(Section::new(PAGE))
        .section(Section::new(PAGE.rotated()));
    let pages = layout(&document, &Fonts::new()).unwrap().pages;

    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].size.height.to_bits(), 200.0_f32.to_bits());
}

#[test]
fn an_invisible_background_is_dropped() {
    let page = layout_one(Section::new(PAGE).background(Color::TRANSPARENT)).unwrap();
    assert_eq!(page.background, None);
}

#[test]
fn a_document_needs_a_section() {
    assert_eq!(
        layout(&Document::new(), &Fonts::new()),
        Err(LayoutError::NoSections)
    );
}

#[test]
fn page_size_must_be_in_range() {
    for side in [0.0, 2.9, 14400.5, -10.0, f32::NAN, f32::INFINITY] {
        let result = layout_one(Section::new(PageSize::new(pt(side), pt(100.0))));
        assert!(
            matches!(result, Err(LayoutError::PageSizeOutOfRange { .. })),
            "{side} was accepted"
        );
    }
}

#[test]
fn margins_must_be_valid() {
    for points in [-1.0, f32::NAN, f32::INFINITY] {
        let result = layout_one(Section::new(PAGE).margin(pt(points)));
        assert!(
            matches!(
                result,
                Err(LayoutError::InvalidLength {
                    property: "page margin",
                    ..
                })
            ),
            "{points} was accepted"
        );
    }
}

#[test]
fn content_needs_room() {
    assert_eq!(
        layout_one(Section::new(PAGE).margin(pt(50.0))),
        Err(LayoutError::NoRoomForContent)
    );
}
