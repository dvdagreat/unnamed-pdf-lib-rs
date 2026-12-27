#![allow(clippy::unwrap_used)]

use lopdf::{Dictionary, Object};
use unnamed_pdf::{Document, Fonts, PageSize, Paragraph, Section, Span, bundled, render};

fn pdf(section: Section) -> lopdf::Document {
    let fonts = Fonts::new().family(bundled::inter().unwrap());
    let bytes = render(&Document::new().section(section), &fonts)
        .unwrap()
        .bytes;
    lopdf::Document::load_mem(&bytes).unwrap()
}

fn links(file: &lopdf::Document) -> Vec<&Dictionary> {
    file.objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .filter(|entry| {
            entry
                .get(b"Subtype")
                .is_ok_and(|kind| kind.as_name().is_ok_and(|name| name == b"Link"))
        })
        .collect()
}

/// The items of the structure element with this role.
fn items<'a>(file: &'a lopdf::Document, role: &[u8]) -> &'a [Object] {
    let element = file
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .find(|entry| {
            entry
                .get(b"S")
                .is_ok_and(|kind| kind.as_name().is_ok_and(|name| name == role))
        })
        .unwrap();
    element.get(b"K").unwrap().as_array().unwrap()
}

#[test]
fn a_web_address_is_opened() {
    let paragraph = Paragraph::new("Go").link("https://example.com/ü");
    let file = pdf(Section::new(PageSize::A4).child(paragraph));
    let links = links(&file);
    let action = links[0].get(b"A").unwrap().as_dict().unwrap();
    assert_eq!(
        action.get(b"URI").unwrap().as_str().unwrap(),
        b"https://example.com/%C3%BC"
    );
}

#[test]
fn a_component_is_found_on_its_page() {
    let section = Section::new(PageSize::A4)
        .child(Paragraph::new("Go").link("#end"))
        .child(Paragraph::new("End").id("end").break_before(true));
    let file = pdf(section);
    let links = links(&file);
    let place = links[0].get(b"Dest").unwrap().as_array().unwrap();
    assert_eq!(
        place[0].as_reference().unwrap(),
        *file.get_pages().get(&2).unwrap()
    );
}

#[test]
fn a_link_is_read_where_it_is_in_the_sentence() {
    let paragraph = Paragraph::new("before ")
        .span(Span::new("link").link("https://example.com"))
        .span(" after");
    let file = pdf(Section::new(PageSize::A4).child(paragraph));
    let is_tag: Vec<bool> = items(&file, b"P")
        .iter()
        .map(|item| item.as_reference().is_ok())
        .collect();
    assert_eq!(is_tag, [false, true, false]);

    // The text and the clickable area.
    assert_eq!(items(&file, b"Link").len(), 2);
}
