//! Rules that hold for every document. `PROPTEST_CASES` sets how many are tried.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use layout::{Layout, PaintItem, TagId};
use proptest::prelude::*;
use unnamed_pdf::{Document, Fonts, Image, bundled, json, render};

const TOLERANCE: f32 = 0.1;

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    Fonts::new()
        .family(bundled::inter().unwrap())
        .emoji(bundled::emoji().unwrap())
});

static IMAGE: LazyLock<Image> =
    LazyLock::new(|| Image::new(include_bytes!("../../../tests/images/alpha.png")).unwrap());

/// A document that failed tests show as JSON, so it can be tried again.
#[derive(Clone)]
struct Design(Document);

impl fmt::Debug for Design {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&json::write(&self.0).unwrap_or_default())
    }
}

impl Design {
    fn with_image(&self) -> Document {
        let document = self.0.clone();
        document.image(testing::IMAGE_NAME, IMAGE.clone())
    }
}

fn design() -> impl Strategy<Value = Design> {
    testing::document().prop_map(Design)
}

fn flowing_design() -> impl Strategy<Value = Design> {
    testing::flowing_document().prop_map(Design)
}

fn arrange(document: &Document) -> Layout {
    layout::layout(document, &FONTS).unwrap()
}

/// The parts of each text that are on any page, with the complete text.
fn painted_text(layout: &Layout) -> HashMap<TagId, (String, Vec<std::ops::Range<usize>>)> {
    let mut found: HashMap<TagId, (String, Vec<_>)> = HashMap::new();
    let items = layout.pages.iter().flat_map(|page| &page.items);
    for item in items {
        if let PaintItem::Text(text) = item
            && let Some(tag) = text.tag
        {
            let entry = found
                .entry(tag)
                .or_insert_with(|| (text.text.to_string(), Vec::new()));
            entry
                .1
                .extend(text.runs.iter().map(|run| run.range.clone()));
        }
    }
    found
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_document_renders(design in design()) {
        let document = design.with_image();
        let output = render(&document, &FONTS);
        prop_assert!(output.is_ok(), "{:?}", output.err());

        let file = lopdf::Document::load_mem(&output.unwrap().bytes);
        prop_assert!(file.is_ok(), "{:?}", file.err());
        prop_assert_eq!(file.unwrap().get_pages().len(), arrange(&document).pages.len());
    }

    #[test]
    fn json_keeps_every_document(design in design()) {
        let text = json::write(&design.0).unwrap();
        prop_assert!(json::read(&text).unwrap() == design.0);
    }

    #[test]
    fn the_same_document_gives_the_same_file(design in design()) {
        let document = design.with_image();
        let first = render(&document, &FONTS).unwrap().bytes;
        prop_assert!(first == render(&document, &FONTS).unwrap().bytes);
    }

    #[test]
    fn no_text_is_lost(design in flowing_design()) {
        for (text, mut ranges) in painted_text(&arrange(&design.0)).into_values() {
            ranges.sort_by_key(|range| range.start);
            let mut end = 0;
            for range in ranges {
                let skipped = &text[end..range.start.max(end)];
                prop_assert!(skipped.trim().is_empty(), "{skipped:?} is missing in {text:?}");
                prop_assert!(range.start >= end, "{text:?} is painted twice");
                end = range.end;
            }
            prop_assert!(text[end..].trim().is_empty(), "the end of {text:?} is missing");
        }
    }

    #[test]
    fn no_line_is_cut_by_the_end_of_a_page(design in flowing_design()) {
        let layout = arrange(&design.0);
        for page in &layout.pages {
            for item in &page.items {
                let PaintItem::Text(text) = item else { continue };
                let area = page.content;
                let bottom = area.y + area.height + TOLERANCE;
                if text.runs.iter().any(|run| run.size > area.height / 2.0) {
                    continue;
                }
                for run in &text.runs {
                    let is_inside = (area.y..=bottom).contains(&run.baseline);
                    prop_assert!(is_inside, "{:?} is cut", text.text);
                }
            }
        }
    }
}
