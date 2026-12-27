#![allow(clippy::unwrap_used)]

use document::{Color, Metadata};
use layout::{Layout, Page, PaintItem, PaintedBox, Radii, Rect, Size, Tags};
use pdf::{Accessibility, write};
use text::Fonts;

const SIZE: Size = Size {
    width: 100.0,
    height: 100.0,
};

fn page(colors: &[Color]) -> Page {
    let paint = |&color: &Color| {
        PaintItem::Box(PaintedBox {
            rect: Rect::covering(SIZE),
            visible: None,
            radii: Radii::default(),
            background: Some(color),
            border: None,
        })
    };
    Page {
        size: SIZE,
        content: Rect::covering(SIZE),
        background: None,
        items: colors.iter().map(paint).collect(),
    }
}

fn pdf_text(pages: &[Page]) -> String {
    let layout = Layout {
        pages: pages.to_vec(),
        tags: Tags::default(),
        problems: Vec::new(),
    };
    let bytes = write(
        &layout,
        &Fonts::new(),
        &Metadata::default(),
        Accessibility::Incomplete,
    )
    .unwrap();
    let mut file = lopdf::Document::load_mem(&bytes).unwrap();
    file.decompress();
    let mut readable = Vec::new();
    file.save_to(&mut readable).unwrap();
    String::from_utf8_lossy(&readable).into_owned()
}

fn count(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

#[test]
fn opaque_colors_need_no_transparency() {
    let text = pdf_text(&[page(&[Color::BLACK, Color::WHITE])]);
    assert_eq!(count(&text, "/ca "), 0);
    assert_eq!(count(&text, "/Transparency"), 0);
}

#[test]
fn pages_share_one_state_for_each_alpha() {
    let faded = page(&[Color::BLACK.with_alpha(51), Color::WHITE.with_alpha(51)]);
    let text = pdf_text(&[faded.clone(), faded]);

    assert_eq!(count(&text, "/ca 0.2"), 1);
    assert_eq!(count(&text, "/Alpha51 gs"), 2);
    assert_eq!(count(&text, "/Transparency"), 2);
}

#[test]
fn opacity_is_restored_for_opaque_colors() {
    let text = pdf_text(&[page(&[Color::BLACK.with_alpha(51), Color::BLACK])]);
    let faded = text.find("/Alpha51 gs");
    let restored = text.find("/Alpha255 gs");
    assert!(faded.is_some() && faded < restored);
}
