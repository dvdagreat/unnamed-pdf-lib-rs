#![allow(clippy::unwrap_used)]

use unnamed_pdf::{Color, Document, Fonts, Image, PageSize, Picture, Section, pt, render};

const CHECK: &[u8] = include_bytes!("../../../tests/images/check.svg");
const SHAPES: &[u8] = include_bytes!("../../../tests/images/shapes.svg");

fn readable(pictures: impl IntoIterator<Item = Picture>) -> String {
    let section = pictures
        .into_iter()
        .fold(Section::new(PageSize::A4), Section::child);
    let bytes = render(&Document::new().section(section), &Fonts::new())
        .unwrap()
        .bytes;
    let mut file = lopdf::Document::load_mem(&bytes).unwrap();
    file.decompress();
    let mut text = Vec::new();
    file.save_to(&mut text).unwrap();
    String::from_utf8_lossy(&text).into_owned()
}

fn count(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

#[test]
fn an_icon_is_stored_once_for_each_color() {
    let icon = |color| Picture::icon(Image::new(CHECK).unwrap(), pt(12.0)).color(color);
    let red = Color::rgb(255, 0, 0);
    let blue = Color::rgb(0, 0, 255);
    let text = readable([icon(red), icon(red), icon(blue)]);
    assert_eq!(count(&text, "/Subtype/Form"), 2);
    assert!(text.contains("1 0 0 rg") && text.contains("0 0 1 rg"));
}

#[test]
fn a_color_does_not_matter_for_a_drawing_that_has_its_own() {
    let picture = || Picture::new(Image::new(SHAPES).unwrap());
    let alone = readable([picture()]);
    let twice = readable([picture(), picture().color(Color::WHITE)]);
    assert_eq!(
        count(&alone, "/Subtype/Form"),
        count(&twice, "/Subtype/Form")
    );
}

#[test]
fn gradients_that_fade_out_use_a_mask() {
    let text = readable([Picture::new(Image::new(SHAPES).unwrap())]);
    assert!(text.contains("/ShadingType 2") && text.contains("/ShadingType 3"));
    assert!(text.contains("/Luminosity") && text.contains("/Multiply"));
}
