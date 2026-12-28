#![allow(clippy::unwrap_used)]

use document::{Document, Metadata, PageSize, Paragraph, Section, pt};
use layout::{PaintItem, layout};
use pdf::{Accessibility, write};
use text::{FontFamily, Fonts};

#[test]
fn glyphs_above_the_baseline_are_raised_and_then_lowered_again() {
    let fonts = Fonts::new().family(FontFamily::new("Inter", fonts::INTER.regular).unwrap());
    let section = Section::new(PageSize::A6).child(Paragraph::new("abc").size(pt(10.0)));
    let document = Document::new().section(section);
    let mut layout = layout(&document, &fonts).unwrap();
    let PaintItem::Text(text) = &mut layout.pages[0].items[0] else {
        unreachable!()
    };
    text.runs[0].glyphs[1].y_offset = 2.5;

    let bytes = write(
        layout.pages,
        &layout.tags,
        &fonts,
        &Metadata::default(),
        Accessibility::Incomplete,
    )
    .unwrap();
    let file = lopdf::Document::load_mem(&bytes).unwrap();
    let page = file.get_pages()[&1];
    let content = String::from_utf8_lossy(&file.get_page_content(page)).into_owned();
    let operators: Vec<&str> = content
        .lines()
        .filter(|line| line.ends_with("Ts") || line.ends_with("Tj"))
        .map(|line| line.rsplit(' ').next().unwrap_or_default())
        .collect();
    assert_eq!(operators, ["Tj", "Ts", "Tj", "Ts", "Tj"]);
    assert!(content.contains("\n2.5 Ts") && content.contains("\n0 Ts"));
}
