#![allow(clippy::unwrap_used)]

use unnamed_pdf::{Document, Fonts, PageSize, Paragraph, Section, Table, bundled, mm, render};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

const FEW: usize = 200;
const MANY: usize = 800;

/// The most memory in use at one time while rendering, without the document itself.
fn peak_bytes(section: Section, fonts: &Fonts) -> usize {
    let document = Document::new().section(section);
    let profiler = dhat::Profiler::builder().testing().build();
    render(&document, fonts).unwrap();
    let peak = dhat::HeapStats::get().max_bytes;
    drop(profiler);
    peak
}

/// Compares two sizes, because fonts need the same memory in both.
fn bytes_per_item(section: impl Fn(usize) -> Section, fonts: &Fonts) -> usize {
    let few = peak_bytes(section(FEW), fonts);
    let many = peak_bytes(section(MANY), fonts);
    many.saturating_sub(few) / (MANY - FEW)
}

fn table(rows: usize) -> Section {
    let row = |index: usize| [format!("Service package {index}"), format!("${index}.00")];
    let table = (0..rows).fold(Table::new(), |table, index| table.row(row(index)));
    Section::new(PageSize::A4).margin(mm(18.0)).child(table)
}

fn paragraphs(count: usize) -> Section {
    let text = "The quick brown fox jumps over the lazy dog. ".repeat(8);
    (0..count).fold(Section::new(PageSize::A4), |section, _| {
        section.child(Paragraph::new(text.clone()))
    })
}

#[test]
fn memory_grows_slowly_with_the_document() {
    let fonts = Fonts::new().family(bundled::inter().unwrap());

    let row = bytes_per_item(table, &fonts);
    assert!(row < 3_000, "a table row needs {row} bytes");

    let paragraph = bytes_per_item(paragraphs, &fonts);
    assert!(paragraph < 20_000, "a paragraph needs {paragraph} bytes");
}
