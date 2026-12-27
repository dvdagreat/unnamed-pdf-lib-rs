#![allow(clippy::unwrap_used)]

use document::{
    Color, Container, Document, Edges, Heading, Layer, PageSize, Paragraph, Position, Section,
    Span, Watermark, pt,
};
use layout::{LayoutError, Page, PaintItem, PaintedText, layout};
use text::{FontFamily, Fonts};

fn inter() -> Fonts {
    let inter = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    Fonts::new().family(inter)
}

fn pages(document: &Document) -> Vec<Page> {
    layout(document, &inter()).unwrap().pages
}

fn page() -> Section {
    Section::new(PageSize::new(pt(200.0), pt(300.0))).margin(pt(40.0))
}

fn block(height: f32) -> Container {
    Container::new().height(pt(height)).background(Color::BLACK)
}

fn page_label() -> Paragraph {
    Paragraph::new("Page ")
        .span(Span::page_number())
        .span(" of ")
        .span(Span::page_count())
        .size(pt(8.0))
}

fn all_texts(items: &[PaintItem]) -> Vec<&PaintedText> {
    items
        .iter()
        .flat_map(|item| match item {
            PaintItem::Text(text) => vec![text],
            PaintItem::Rotated(rotated) => all_texts(&rotated.items),
            _ => Vec::new(),
        })
        .collect()
}

fn words(page: &Page) -> Vec<&str> {
    all_texts(&page.items)
        .iter()
        .map(|text| &*text.text)
        .collect()
}

fn box_tops(page: &Page) -> Vec<f32> {
    page.items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted.rect.y),
            _ => None,
        })
        .collect()
}

fn is_close(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.05
}

#[test]
fn page_numbers_count_the_whole_document() {
    let section = || page().footer(page_label());
    let document = Document::new()
        .section(section().child(block(500.0)))
        .section(section());
    let pages = pages(&document);
    let labels: Vec<&str> = pages.iter().flat_map(words).collect();
    assert_eq!(
        labels,
        ["Page 1 of 4", "Page 2 of 4", "Page 3 of 4", "Page 4 of 4"]
    );
}

#[test]
fn page_numbers_work_in_watermarks_and_headings() {
    let number = Heading::new("Page ").span(Span::page_number());
    let document = Document::new()
        .watermark(Watermark::new(Container::new().child(page_label())))
        .section(page().header(number).child(block(300.0)));
    let labels: Vec<Vec<String>> = pages(&document)
        .iter()
        .map(|page| words(page).into_iter().map(str::to_owned).collect())
        .collect();
    assert_eq!(
        labels,
        [["Page 1 of 2", "Page 1"], ["Page 2 of 2", "Page 2"]]
    );
}

#[test]
fn page_numbers_do_not_work_in_the_content() {
    let document = Document::new().section(page().child(page_label()));
    assert_eq!(
        layout(&document, &inter()),
        Err(LayoutError::PageNumberInContent)
    );
}

#[test]
fn headers_and_footers_are_centered_in_the_margins() {
    let section = page().header(block(10.0)).footer(block(20.0));
    let pages = pages(&Document::new().section(section));
    let tops = box_tops(&pages[0]);
    assert!(
        is_close(tops[0], 15.0) && is_close(tops[1], 270.0),
        "{tops:?}"
    );
}

#[test]
fn a_tall_header_pushes_the_content_down() {
    let section = page()
        .header(block(50.0).margin(Edges::new(pt(5.0), pt(0.0), pt(6.0), pt(0.0))))
        .child(block(10.0));
    let pages = pages(&Document::new().section(section));
    let tops = box_tops(&pages[0]);
    assert!(
        is_close(tops[0], 5.0) && is_close(tops[1], 61.0),
        "{tops:?}"
    );
    assert!(is_close(pages[0].content.height, 199.0));
}

#[test]
fn repeated_text_has_no_tag() {
    let document = Document::new()
        .watermark(Watermark::new(Paragraph::new("DRAFT")))
        .section(
            page()
                .header(Paragraph::new("Header"))
                .child(Paragraph::new("Body")),
        );
    let pages = pages(&document);
    let tagged: Vec<(&str, bool)> = all_texts(&pages[0].items)
        .iter()
        .map(|text| (&*text.text, text.tag.is_some()))
        .collect();
    assert_eq!(
        tagged,
        [("DRAFT", false), ("Header", false), ("Body", true)]
    );
}

#[test]
fn a_watermark_is_centered_on_every_page() {
    let document = Document::new()
        .watermark(Watermark::new(block(20.0).width(pt(60.0))).rotate(-45.0))
        .section(page().child(block(400.0)));
    for page in pages(&document) {
        let PaintItem::Rotated(rotated) = &page.items[0] else {
            unreachable!("the watermark comes first");
        };
        let PaintItem::Box(painted) = &rotated.items[0] else {
            unreachable!("the watermark is a box");
        };
        assert!(is_close(painted.rect.x, 70.0) && is_close(painted.rect.y, 140.0));
        assert!(is_close(rotated.center_x, 100.0) && is_close(rotated.center_y, 150.0));
        assert!(is_close(rotated.degrees, -45.0));
    }
}

#[test]
fn a_watermark_can_be_placed_from_the_edges_of_the_page() {
    let corner = block(10.0)
        .width(pt(10.0))
        .position(Position::Absolute)
        .right(pt(5.0))
        .bottom(pt(6.0));
    let document = Document::new()
        .watermark(Watermark::new(corner))
        .section(page());
    let pages = pages(&document);
    let PaintItem::Rotated(rotated) = &pages[0].items[0] else {
        unreachable!("there is only a watermark");
    };
    let PaintItem::Box(painted) = &rotated.items[0] else {
        unreachable!("the watermark is a box");
    };
    assert!(is_close(painted.rect.x, 185.0) && is_close(painted.rect.y, 284.0));
}

#[test]
fn layers_are_stacked_by_their_order() {
    let label = |text: &str| Paragraph::new(text);
    let section = page()
        .child(label("content"))
        .layer(Layer::new("top").order(5).child(label("top")))
        .layer(Layer::new("below").order(-1).child(label("below")))
        .layer(Layer::new("above").child(label("above")));
    let pages = pages(&Document::new().section(section));
    assert_eq!(words(&pages[0]), ["below", "content", "above", "top"]);
}

#[test]
fn layers_do_not_push_each_other() {
    let section = page()
        .child(block(30.0))
        .layer(Layer::new("stamp").child(block(10.0)));
    let pages = pages(&Document::new().section(section));
    let tops = box_tops(&pages[0]);
    assert!(is_close(tops[0], 40.0) && is_close(tops[1], 40.0));
}

#[test]
fn a_long_layer_adds_pages() {
    let section = page()
        .child(block(30.0))
        .layer(Layer::new("long").child(block(400.0)));
    assert_eq!(pages(&Document::new().section(section)).len(), 2);
}
