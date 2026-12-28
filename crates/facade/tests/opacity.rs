#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use lopdf::Dictionary;
use unnamed_pdf::{
    Color, Container, Document, Fonts, Heading, PageSize, Paragraph, Section, bundled, render,
};

fn pdf(section: Section) -> lopdf::Document {
    let fonts = Fonts::new().family(bundled::inter().unwrap());
    let bytes = render(&Document::new().section(section), &fonts)
        .unwrap()
        .bytes;
    lopdf::Document::load_mem(&bytes).unwrap()
}

fn page() -> Section {
    Section::new(PageSize::A5)
}

/// The groups that are drawn by themselves, with their object numbers.
fn groups(file: &lopdf::Document) -> Vec<(u32, &Dictionary)> {
    file.objects
        .iter()
        .filter_map(|(id, object)| Some((id.0, &object.as_stream().ok()?.dict)))
        .filter(|(_, dictionary)| dictionary.has(b"Group"))
        .collect()
}

#[test]
fn tags_refer_to_text_inside_of_a_faded_component() {
    let card = Container::new()
        .opacity(0.5)
        .background(Color::BLACK)
        .child(Heading::new("Title"))
        .child(Paragraph::new("Text"));
    let file = pdf(page().child(card).child(Paragraph::new("After")));

    let groups = groups(&file);
    let [(id, group)] = groups.as_slice() else {
        unreachable!()
    };
    assert!(group.has(b"StructParents"));

    let streams: Vec<u32> = file
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok()?.get(b"K").ok()?.as_array().ok())
        .flatten()
        .filter_map(|item| item.as_dict().ok()?.get(b"Stm").ok()?.as_reference().ok())
        .map(|reference| reference.0)
        .collect();
    assert_eq!(streams, [*id, *id], "the heading and the text");
}

#[test]
fn links_and_bookmarks_work_inside_of_a_faded_component() {
    let faded = Container::new()
        .opacity(0.5)
        .child(Heading::new("Title"))
        .child(Paragraph::new("Go").link("https://example.com"));
    let file = pdf(page().child(faded));
    let kinds: BTreeSet<&[u8]> = file
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok()?.get(b"Subtype").ok()?.as_name().ok())
        .collect();
    assert!(kinds.contains(&b"Link"[..]));
    assert!(file.catalog().unwrap().has(b"Outlines"));
}

#[test]
fn a_solid_component_needs_no_group() {
    let file = pdf(page().child(Paragraph::new("Text").opacity(1.0)));
    assert_eq!(groups(&file), []);
}

#[test]
fn opacity_must_be_between_zero_and_one() {
    for opacity in [-0.1, 1.1, f32::NAN] {
        let document = Document::new().section(page().child(Container::new().opacity(opacity)));
        let error = render(&document, &Fonts::new()).unwrap_err();
        assert!(error.to_string().starts_with("opacity is"), "{error}");
    }
}
