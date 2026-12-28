//! Rules that hold for every document. `PROPTEST_CASES` sets how many are tried.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use layout::{Layout, PaintItem, PaintedText, TagId};
use proptest::prelude::*;
use unnamed_pdf::{
    Component, Container, Document, Fonts, Image, Paragraph, ProblemKind, ReadingDirection, Span,
    SpanContent, TextBlock, Watermark, bundled, json, render,
};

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

/// All texts of a page, watermarks included.
fn texts_in(items: &[PaintItem]) -> Vec<&PaintedText> {
    items
        .iter()
        .flat_map(|item| match item {
            PaintItem::Text(text) => vec![text],
            PaintItem::Rotated(group) => texts_in(&group.items),
            PaintItem::Faded(group) => texts_in(&group.items),
            _ => Vec::new(),
        })
        .collect()
}

/// The numbers that a document shows, found in a watermark that is added to it.
struct Numbers {
    pages: [String; 2],
    count: String,
}

impl Numbers {
    const IDS: [&str; 2] = ["first", "second"];
    const MARK: &str = "numbers";

    fn add_to(document: &mut Document) {
        let list = Paragraph::new(format!("{}\n", Self::MARK))
            .span(Span::page_of(Self::IDS[0]))
            .span("\n")
            .span(Span::page_of(Self::IDS[1]))
            .span("\n")
            .span(Span::page_count());
        document.watermark = Some(match document.watermark.take() {
            Some(watermark) => watermark.child(list),
            None => Watermark::new(list),
        });
    }

    fn find(layout: &Layout) -> Self {
        let texts = texts_in(&layout.pages[0].items);
        let is_list = |text: &&&PaintedText| text.text.starts_with(Self::MARK);
        let list = texts.iter().find(is_list).unwrap();
        let mut numbers = list.text.lines().skip(1).map(str::to_owned);
        let mut next = || numbers.next().unwrap();
        Self {
            pages: [next(), next()],
            count: next(),
        }
    }

    /// Replaces the references in the content with text.
    fn write_into(&self, document: &mut Document) {
        for section in &mut document.sections {
            let layers = section.layers.iter_mut();
            let layers = layers.flat_map(|layer| &mut layer.children);
            for component in section.children.iter_mut().chain(layers) {
                self.write_into_component(component);
            }
        }
    }

    fn write_into_component(&self, component: &mut Component) {
        match component {
            Component::Container(container) => self.write_into_container(container),
            Component::Heading(heading) => self.write_into_text(&mut heading.content),
            Component::Paragraph(paragraph) => self.write_into_text(&mut paragraph.content),
            Component::List(list) => {
                for item in &mut list.items {
                    self.write_into_container(&mut item.content);
                }
            }
            Component::Table(table) => {
                let rows = table.header.iter_mut().chain(&mut table.rows);
                for cell in rows.flat_map(|row| &mut row.cells) {
                    self.write_into_container(&mut cell.content);
                }
            }
            Component::Divider(_) | Component::Picture(_) => {}
        }
    }

    fn write_into_container(&self, container: &mut Container) {
        for component in &mut container.children {
            self.write_into_component(component);
        }
    }

    fn write_into_text(&self, text: &mut TextBlock) {
        for span in &mut text.spans {
            let number = match &span.content {
                SpanContent::PageOf(id) => {
                    let index = Self::IDS.iter().position(|known| known == id);
                    index.map_or("?", |index| self.pages[index].as_str())
                }
                SpanContent::PageCount => &self.count,
                SpanContent::Text(_) | SpanContent::PageNumber => continue,
            };
            span.content = SpanContent::Text(number.to_owned());
        }
    }
}

fn is_about_references(kind: &ProblemKind) -> bool {
    matches!(kind, ProblemKind::UnknownLinkTarget { .. })
}

fn is_wrong_number(kind: &ProblemKind) -> bool {
    matches!(kind, ProblemKind::WrongPageNumber { .. })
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
    /// Texts of a target start with `target-3 is here`, those of a reference say
    /// `target-3 is on page 7.`.
    #[test]
    fn references_show_the_page_of_their_target(
        design in testing::referring_document().prop_map(Design)
    ) {
        let layout = arrange(&design.0);
        let mut starts = HashMap::new();
        let mut references = Vec::new();
        for (number, page) in (1_usize..).zip(&layout.pages) {
            for text in texts_in(&page.items) {
                if let Some((id, _)) = text.text.split_once(" is here") {
                    starts.entry(id).or_insert(number);
                } else if let Some((id, shown)) = text.text.split_once(" is on page ") {
                    references.push((id, shown.trim_end_matches('.')));
                }
            }
        }
        let mut wrong = Vec::new();
        for (id, shown) in references {
            let Some(&actual) = starts.get(id) else {
                prop_assert_eq!(shown, "?");
                continue;
            };
            let shown: usize = shown.parse().unwrap();
            if shown != actual {
                wrong.push(ProblemKind::WrongPageNumber { shown, actual });
            }
        }
        // Other texts have references too.
        let reported: Vec<_> = layout
            .problems
            .iter()
            .filter(|problem| is_wrong_number(&problem.kind))
            .filter(|problem| {
                let element = problem.element.as_deref();
                element.is_some_and(|id| id.starts_with("reference"))
            })
            .map(|problem| &problem.kind)
            .collect();
        prop_assert!(wrong.iter().all(|kind| reported.contains(&kind)), "{wrong:?}");
        prop_assert!(reported.iter().all(|kind| wrong.contains(kind)), "{reported:?}");
    }

    #[test]
    fn references_look_like_written_numbers(design in design()) {
        let mut document = design.with_image();
        // The direction of a list comes from its first text, and a reference is none.
        document.metadata.reading_direction = ReadingDirection::RightToLeft;
        Numbers::add_to(&mut document);
        let mut shown = arrange(&document);
        prop_assume!(!shown.problems.iter().any(|problem| is_wrong_number(&problem.kind)));

        Numbers::find(&shown).write_into(&mut document);
        let mut written = arrange(&document);
        for layout in [&mut shown, &mut written] {
            layout.problems.retain(|problem| !is_about_references(&problem.kind));
        }
        prop_assert!(shown == written);
    }
}
