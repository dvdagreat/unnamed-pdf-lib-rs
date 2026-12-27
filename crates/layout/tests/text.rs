#![allow(clippy::unwrap_used)]

use document::{
    Container, Document, Heading, HeadingLevel, PageSize, Paragraph, Section, Span, TextAlign,
    TextStyle, pt,
};
use layout::{LayoutError, PaintItem, PaintedText, TextRole, layout};
use text::{FontFamily, Fonts};

const TEXT: &str = "Several words that need more than one line in a narrow column of text";
const WIDTH: f32 = 150.0;

fn inter() -> Fonts {
    let family = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    Fonts::new().family(family)
}

fn try_texts(section: Section) -> Result<Vec<PaintedText>, LayoutError> {
    let document = Document::new().section(section);
    let page = layout(&document, &inter())?.pages.remove(0);
    Ok(page
        .items
        .into_iter()
        .filter_map(|item| match item {
            PaintItem::Text(text) => Some(text),
            PaintItem::Box(_) | PaintItem::Rotated(_) => None,
        })
        .collect())
}

fn page() -> Section {
    Section::new(PageSize::new(pt(WIDTH + 20.0), pt(400.0))).margin(pt(10.0))
}

fn paint(paragraph: Paragraph) -> PaintedText {
    try_texts(page().child(paragraph)).unwrap().remove(0)
}

/// Left and right edge of the visible text of each line, measured from the content area.
fn line_edges(text: &PaintedText) -> Vec<(f32, f32)> {
    text.runs
        .chunk_by(|a, b| a.baseline.to_bits() == b.baseline.to_bits())
        .map(|line| {
            let visible =
                |run: &&layout::PaintedRun| !text.text[run.range.clone()].trim().is_empty();
            let runs: Vec<_> = line.iter().filter(visible).collect();
            let left = runs.iter().map(|run| run.x).fold(f32::INFINITY, f32::min);
            let right = runs
                .iter()
                .map(|run| run.x + run.glyphs.iter().map(|glyph| glyph.advance).sum::<f32>())
                .fold(0.0, f32::max);
            (left - 10.0, right - 10.0)
        })
        .collect()
}

fn is_close(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.05
}

#[test]
fn text_is_placed_according_to_its_alignment() {
    let edges = |align| line_edges(&paint(Paragraph::new(TEXT).align(align)));

    assert!(
        edges(TextAlign::Left)
            .iter()
            .all(|line| is_close(line.0, 0.0))
    );
    assert!(
        edges(TextAlign::Start)
            .iter()
            .all(|line| is_close(line.0, 0.0))
    );
    assert!(
        edges(TextAlign::Right)
            .iter()
            .all(|line| is_close(line.1, WIDTH))
    );
    assert!(
        edges(TextAlign::End)
            .iter()
            .all(|line| is_close(line.1, WIDTH))
    );
    assert!(
        edges(TextAlign::Center)
            .iter()
            .all(|line| is_close(line.0, WIDTH - line.1))
    );
}

#[test]
fn justified_text_fills_every_line_but_the_last() {
    let edges = line_edges(&paint(Paragraph::new(TEXT).align(TextAlign::Justify)));
    let (last, others) = edges.split_last().unwrap();
    assert!(others.len() > 1);
    assert!(
        others
            .iter()
            .all(|line| is_close(line.0, 0.0) && is_close(line.1, WIDTH)),
        "{others:?}"
    );
    assert!(last.1 < WIDTH - 1.0);
}

#[test]
fn a_box_is_as_tall_as_its_text() {
    let boxed = Container::new()
        .border(pt(2.0), document::Color::BLACK)
        .child(Paragraph::new("One line").size(pt(10.0)).line_height(2.0));
    let document = Document::new().section(page().child(boxed));
    let pages = layout(&document, &inter()).unwrap().pages;
    let PaintItem::Box(painted) = &pages[0].items[0] else {
        unreachable!("the box comes first");
    };
    assert!(is_close(painted.rect.height, 24.0));
}

#[test]
fn following_components_start_below_the_text() {
    let texts = try_texts(
        page()
            .child(Paragraph::new(TEXT))
            .child(Paragraph::new("Next")),
    )
    .unwrap();
    let last_baseline = texts[0].runs.last().unwrap().baseline;
    assert!(texts[1].runs[0].baseline > last_baseline + 10.0);
}

#[test]
fn headings_are_bold_and_sized_by_level() {
    let texts = try_texts(
        page()
            .child(Heading::new("One"))
            .child(Heading::new("Two").level(HeadingLevel::Two))
            .child(Heading::new("Own size").size(pt(9.0))),
    )
    .unwrap();
    let sizes: Vec<f32> = texts.iter().map(|text| text.runs[0].size).collect();

    assert!(is_close(sizes[0], 24.0) && is_close(sizes[1], 18.0) && is_close(sizes[2], 9.0));
    assert_eq!(texts[1].role, TextRole::Heading(HeadingLevel::Two));
    let regular = paint(Paragraph::new("One")).runs[0].font;
    assert!(texts.iter().all(|text| text.runs[0].font != regular));
}

#[test]
fn styles_come_from_the_nearest_component_that_sets_them() {
    let document = Document::new()
        .text_style(TextStyle {
            size: Some(pt(20.0)),
            ..TextStyle::default()
        })
        .section(page().child(Paragraph::new("document ").span(Span::new("span").size(pt(8.0)))));
    let pages = layout(&document, &inter()).unwrap().pages;
    let PaintItem::Text(text) = &pages[0].items[0] else {
        unreachable!("there is only text");
    };
    assert!(is_close(text.runs[0].size, 20.0) && is_close(text.runs[1].size, 8.0));
}

#[test]
fn an_underline_spans_all_words_of_its_text() {
    let text = paint(Paragraph::new("two words").underline(true));
    let line = text.decorations[0].rect;
    let (left, right) = line_edges(&text)[0];
    assert_eq!(text.decorations.len(), 1);
    assert!(is_close(line.x - 10.0, left) && is_close(line.width, right - left));
    assert!(line.y > text.runs[0].baseline);
}

#[test]
fn a_strikethrough_is_above_the_baseline() {
    let text = paint(Paragraph::new("old price").strikethrough(true));
    assert!(text.decorations[0].rect.y < text.runs[0].baseline);
}

#[test]
fn wrapped_text_is_underlined_on_each_line() {
    let text = paint(Paragraph::new(TEXT).underline(true));
    assert_eq!(text.decorations.len(), line_edges(&text).len());
}

#[test]
fn empty_text_is_not_painted() {
    assert_eq!(try_texts(page().child(Paragraph::new(""))), Ok(Vec::new()));
}

#[test]
fn invalid_sizes_are_rejected() {
    for (expected, paragraph) in [
        ("font size", Paragraph::new("a").size(pt(-1.0))),
        ("font size", Paragraph::new("a").size(pt(f32::NAN))),
        ("line height", Paragraph::new("a").line_height(-1.0)),
    ] {
        assert!(matches!(
            try_texts(page().child(paragraph)),
            Err(LayoutError::InvalidLength { property, .. }) if property == expected
        ));
    }
}
