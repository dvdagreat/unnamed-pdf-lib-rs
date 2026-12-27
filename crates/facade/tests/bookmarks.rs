#![allow(clippy::unwrap_used)]

use lopdf::{Dictionary, Object, ObjectId};
use unnamed_pdf::{
    Bookmarks, Container, Document, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Section,
    Table, bundled, render,
};

fn pdf(document: &Document) -> lopdf::Document {
    let fonts = Fonts::new().family(bundled::inter().unwrap());
    lopdf::Document::load_mem(&render(document, &fonts).unwrap().bytes).unwrap()
}

fn entry(file: &lopdf::Document, id: ObjectId) -> &Dictionary {
    file.get_object(id).unwrap().as_dict().unwrap()
}

/// Reads the titles below an entry with their depth and page.
fn titles(file: &lopdf::Document, parent: &Dictionary, depth: usize) -> Vec<(usize, String, u32)> {
    let mut found = Vec::new();
    let mut next = parent.get(b"First").and_then(Object::as_reference).ok();
    while let Some(id) = next {
        let item = entry(file, id);
        let title = lopdf::decode_text_string(item.get(b"Title").unwrap()).unwrap();
        let place = item.get(b"Dest").unwrap().as_array().unwrap();
        let page = place[0].as_reference().unwrap();
        let pages = file.get_pages();
        let (&number, _) = pages.iter().find(|&(_, &id)| id == page).unwrap();
        found.push((depth, title, number));
        found.extend(titles(file, item, depth + 1));
        next = item.get(b"Next").and_then(Object::as_reference).ok();
    }
    found
}

fn outline(document: &Document) -> Option<Vec<(usize, String, u32)>> {
    let file = pdf(document);
    let root = file.catalog().unwrap().get(b"Outlines").ok()?;
    let root = entry(&file, root.as_reference().unwrap());
    Some(titles(&file, root, 0))
}

fn heading(text: &str, level: HeadingLevel) -> Heading {
    Heading::new(text).level(level)
}

#[test]
fn headings_become_an_outline() {
    let section = Section::new(PageSize::A4)
        .child(heading("One", HeadingLevel::One))
        .child(heading("One\nA  ü", HeadingLevel::Two))
        .child(Container::new().child(heading("Two", HeadingLevel::One).break_before(true)))
        .child(heading("  ", HeadingLevel::Two));
    let expected = [
        (0, "One".to_owned(), 1),
        (1, "One A ü".to_owned(), 1),
        (0, "Two".to_owned(), 2),
    ];
    assert_eq!(
        outline(&Document::new().section(section)).unwrap(),
        expected
    );
}

#[test]
fn repeated_headings_are_listed_once() {
    let rows = (0..100).fold(
        Table::new().header([Container::new().child(Heading::new("Table"))]),
        |table, _| table.row([Container::new().child(Paragraph::new("x"))]),
    );
    let section = Section::new(PageSize::A5)
        .header(Heading::new("Header"))
        .child(rows);
    let document = Document::new().section(section);
    assert!(pdf(&document).get_pages().len() > 1);
    assert_eq!(outline(&document).unwrap(), [(0, "Table".to_owned(), 1)]);
}

#[test]
fn a_document_can_have_no_outline() {
    let section = Section::new(PageSize::A4).child(Heading::new("One"));
    let document = Document::new().section(section);
    assert!(outline(&document).is_some());
    assert_eq!(outline(&document.bookmarks(Bookmarks::None)), None);

    let without_headings = Section::new(PageSize::A4).child(Paragraph::new("x"));
    assert_eq!(outline(&Document::new().section(without_headings)), None);
}
