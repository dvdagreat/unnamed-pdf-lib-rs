#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use lopdf::xref::XrefEntry;
use unnamed_pdf::{Document, Fonts, PageSize, Section, Table, bundled, render};

fn table(rows: usize) -> Vec<u8> {
    let table = (0..rows).fold(Table::new(), |table, row| {
        table.row([format!("Item {row}"), "1".to_owned(), "$2.00".to_owned()])
    });
    let document = Document::new().section(Section::new(PageSize::A4).child(table));
    let fonts = Fonts::new().family(bundled::inter().unwrap());
    render(&document, &fonts).unwrap().bytes
}

#[test]
fn small_objects_are_compressed_together() {
    let bytes = table(500);
    let file = lopdf::Document::load_mem(&bytes).unwrap();
    let grouped = |entry: &&XrefEntry| matches!(entry, XrefEntry::Compressed { .. });
    let count = file
        .reference_table
        .entries
        .values()
        .filter(grouped)
        .count();
    assert!(count > 3000, "{count}");

    let groups: BTreeSet<u32> = file
        .reference_table
        .entries
        .values()
        .filter_map(|entry| match entry {
            XrefEntry::Compressed { container, .. } => Some(*container),
            _ => None,
        })
        .collect();
    assert_eq!(groups.len(), count.div_ceil(200));
}

#[test]
fn a_table_row_needs_little_space() {
    let bytes_per_row = (table(1500).len() - table(500).len()) / 1000;
    assert!(bytes_per_row < 200, "{bytes_per_row}");
}

#[test]
fn every_object_can_be_found() {
    let file = lopdf::Document::load_mem(&table(30)).unwrap();
    assert_eq!(file.version, "1.7");
    assert_eq!(file.get_pages().len(), 1);
    let mut missing = Vec::new();
    for object in file.objects.values() {
        let Ok(entries) = object.as_dict() else {
            continue;
        };
        let references = entries
            .iter()
            .filter_map(|(_, value)| value.as_reference().ok());
        missing.extend(references.filter(|id| !file.objects.contains_key(id)));
    }
    assert_eq!(missing, []);
}
