#![allow(clippy::unwrap_used)]

use unnamed_pdf::{Document, Fonts, PageSize, Paragraph, Section, bundled, render};

fn pdf(text: &str) -> lopdf::Document {
    let fonts = Fonts::new()
        .family(bundled::inter().unwrap())
        .emoji(bundled::emoji().unwrap());
    let section = Section::new(PageSize::A4).child(Paragraph::new(text));
    let bytes = render(&Document::new().section(section), &fonts)
        .unwrap()
        .bytes;
    lopdf::Document::load_mem(&bytes).unwrap()
}

/// The number of glyphs in each color font.
fn color_fonts(file: &lopdf::Document) -> Vec<usize> {
    file.objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .filter(|font| {
            font.get(b"Subtype")
                .is_ok_and(|kind| kind.as_name().is_ok_and(|name| name == b"Type3"))
        })
        .map(|font| font.get(b"CharProcs").unwrap().as_dict().unwrap().len())
        .collect()
}

#[test]
fn emoji_can_be_read_as_text() {
    let text = "Shipped 📦 to 👨‍👩‍👧‍👦 🇮🇳";
    let read = pdf(text).extract_text(&[1]).unwrap();
    // The reader guesses where spaces belong.
    let without_spaces = |text: &str| text.replace(char::is_whitespace, "");
    assert_eq!(without_spaces(&read), without_spaces(text));
}

#[test]
fn an_emoji_is_stored_once() {
    assert_eq!(color_fonts(&pdf("😀😀🚀😀")), [2]);
    assert_eq!(color_fonts(&pdf("No emoji")), [0; 0]);
}

#[test]
fn many_emoji_need_several_fonts() {
    let text: String = ('\u{1F400}'..'\u{1F540}').collect();
    let mut sizes = color_fonts(&pdf(&text));
    sizes.sort_unstable();
    assert_eq!(sizes.len(), 2);
    assert_eq!(sizes[1], 256);
}
