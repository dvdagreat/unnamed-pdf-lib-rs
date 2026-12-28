//! Text that shows the page of another component or the number of pages.
#![allow(clippy::unwrap_used)]

use document::{
    Cell, Color, Component, Container, Document, Heading, Justify, Layer, List, ListItem, PageSize,
    Paragraph, Position, Section, Span, Table, Watermark, pt,
};
use layout::{ContentProblem, Layout, Page, PaintItem, ProblemKind, layout};
use text::{FontFamily, Fonts};

const HEIGHT: f32 = 100.0;
const LINE: f32 = 12.0;

fn arrange(document: &Document) -> Layout {
    let inter = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    layout(document, &Fonts::new().family(inter)).unwrap()
}

/// Pages with room for 100 pt of content.
fn section() -> Section {
    Section::new(PageSize::new(pt(220.0), pt(HEIGHT + 40.0))).margin(pt(20.0))
}

fn line(text: impl Into<Span>) -> Paragraph {
    Paragraph::new(text).size(pt(10.0)).line_height(1.2)
}

fn space(height: f32) -> Container {
    Container::new().height(pt(height)).background(Color::BLACK)
}

fn page_of(id: &str) -> Paragraph {
    line(Span::page_of(id))
}

fn texts_in(items: &[PaintItem]) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| match item {
            PaintItem::Text(text) => vec![text.text.to_string()],
            PaintItem::Rotated(group) => texts_in(&group.items),
            _ => Vec::new(),
        })
        .collect()
}

fn texts(page: &Page) -> Vec<String> {
    texts_in(&page.items)
}

/// The page that a reference shows when `target` comes after it.
fn shown_page(target: impl Into<Component>) -> String {
    let document = Document::new().section(section().child(page_of("target")).child(target));
    let layout = arrange(&document);
    assert_eq!(layout.problems, []);
    texts(&layout.pages[0]).remove(0)
}

fn target_page(layout: &Layout) -> Option<usize> {
    let is_target = |item: &PaintItem| matches!(item, PaintItem::LinkTarget { .. });
    let page = layout
        .pages
        .iter()
        .position(|page| page.items.iter().any(is_target))?;
    Some(page + 1)
}

#[test]
fn contents_show_the_pages_of_chapters() {
    let chapter = |id: &str, pages: usize| {
        let section = section().child(Heading::new(id).id(id));
        (1..pages).fold(section, |section, _| {
            section.child(line("more").break_before(true))
        })
    };
    let entry = |id: &str| {
        let number = Span::page_of(id).link(format!("#{id}").as_str());
        line(format!("{id}: ")).span(number)
    };
    let contents = section()
        .child(entry("first"))
        .child(entry("second"))
        .child(entry("third"));
    let document = Document::new()
        .section(contents)
        .section(chapter("first", 3))
        .section(chapter("second", 9))
        .section(chapter("third", 1));
    let layout = arrange(&document);
    assert_eq!(layout.problems, []);
    assert_eq!(layout.pages.len(), 14);
    assert_eq!(
        texts(&layout.pages[0]),
        ["first: 2", "second: 5", "third: 14"]
    );
}

#[test]
fn an_id_can_start_with_a_hash_as_in_a_link() {
    assert_eq!(Span::page_of("#end"), Span::page_of("end"));
}

#[test]
fn the_result_is_the_same_as_with_written_numbers() {
    let document = |first: Span, count: Span| {
        let contents = section()
            .child(line("first ").span(first.link("#first")).id("entry"))
            .child(line("wide").width(pt(1.0)))
            .child(line("of ").span(count));
        let chapter = section()
            .child(Heading::new("Chapter").id("first"))
            .child(line("Back").link("#entry"))
            .child(space(HEIGHT));
        Document::new()
            .section(contents)
            .section(chapter)
            .section(section().child(page_of("first")))
    };
    let shown = arrange(&document(Span::page_of("first"), Span::page_count()));
    let written = arrange(&document("2".into(), "4".into()));
    assert_eq!(shown, written);
}

#[test]
fn references_work_in_all_kinds_of_places() {
    let rows = Table::new().row([Container::new().child(page_of("end"))]);
    let list = List::new([ListItem::new(page_of("end"))]);
    let document = Document::new()
        .section(
            section()
                .header(page_of("end"))
                .footer(
                    line(Span::page_number())
                        .span("-")
                        .span(Span::page_of("end")),
                )
                .child(rows)
                .child(list)
                .child(line("End").id("end").break_before(true))
                .layer(Layer::new("top").child(page_of("end"))),
        )
        .watermark(Watermark::new(page_of("end")));
    let layout = arrange(&document);
    assert_eq!(layout.problems, []);
    assert_eq!(texts(&layout.pages[0]), ["2", "2", "1-2", "2", "2", "2"]);
    assert_eq!(texts(&layout.pages[1]), ["2", "2", "2-2", "End"]);
}

#[test]
fn the_content_can_show_the_number_of_pages() {
    let document = Document::new()
        .section(section().child(line("of ").span(Span::page_count())))
        .section(section().child(space(5.0 * HEIGHT)));
    let layout = arrange(&document);
    assert_eq!(texts(&layout.pages[0]), ["of 6"]);
}

#[test]
fn every_component_with_an_id_has_a_page() {
    let on_next_page =
        |target: Component| Container::new().child(space(HEIGHT - LINE)).child(target);
    let cell = Cell::from(Container::new().id("target").child(line("cell")));
    let item = ListItem::new(Container::new().id("target").child(line("item")));
    let absolute = Container::new()
        .id("target")
        .position(Position::Absolute)
        .top(pt(2.5 * HEIGHT))
        .child(line("absolute"));
    assert_eq!(
        shown_page(on_next_page(Table::new().row([cell]).into())),
        "2"
    );
    assert_eq!(shown_page(on_next_page(List::new([item]).into())), "2");
    assert_eq!(shown_page(absolute), "3");
}

#[test]
fn layers_start_on_the_first_page_of_their_section() {
    let layer = Layer::new("top")
        .child(space(HEIGHT))
        .child(line("End").id("end"));
    let document = Document::new()
        .section(section().child(page_of("end")))
        .section(section().layer(layer));
    assert_eq!(texts(&arrange(&document).pages[0]), ["3"]);
}

#[test]
fn repeated_components_start_on_the_first_page_that_has_them() {
    let content = line(Span::page_of("header"))
        .span(" ")
        .span(Span::page_of("footer"))
        .span(" ")
        .span(Span::page_of("watermark"));
    let document = Document::new()
        .section(section())
        .section(
            section()
                .header(Container::new().child(line("h").id("header")))
                .footer(line("f").id("footer"))
                .child(space(2.0 * HEIGHT)),
        )
        .section(section().child(content))
        .watermark(Watermark::new(line("w").id("watermark")));
    let layout = arrange(&document);
    assert_eq!(texts(&layout.pages[3]), ["w", "2 2 1"]);
}

#[test]
fn a_component_that_moves_to_the_next_page_is_found_there() {
    let text = line("one\ntwo\nthree").id("target").keep_together(true);
    let moved = Container::new()
        .child(space(HEIGHT - 2.5 * LINE))
        .child(text);
    assert_eq!(shown_page(moved), "2");
}

/// The box itself starts on the first page, but nothing of it can be seen there.
#[test]
fn the_first_visible_part_counts() {
    let content = Container::column()
        .id("target")
        .height(pt(1.5 * HEIGHT))
        .justify(Justify::End)
        .child(line("at the end"));
    assert_eq!(shown_page(content.clone()), "2");

    let number = Paragraph::new(Span::page_of("target").link("#target"));
    let layout = arrange(&Document::new().section(section().child(number).child(content)));
    assert_eq!(target_page(&layout), Some(2));
}

#[test]
fn an_empty_component_does_not_add_a_page() {
    let document = Document::new().section(
        section()
            .child(page_of("end"))
            .child(space(HEIGHT - LINE))
            .child(Container::new().id("end")),
    );
    let layout = arrange(&document);
    assert_eq!(layout.pages.len(), 1);
    assert_eq!(texts(&layout.pages[0]), ["1"]);
}

#[test]
fn the_first_of_two_components_with_the_same_id_counts() {
    let twice = Container::new()
        .child(line("a").id("target").break_before(true))
        .child(line("b").id("target").break_before(true));
    assert_eq!(
        shown_page(Container::new().child(line("0")).child(twice)),
        "2"
    );
}

#[test]
fn an_unknown_id_shows_a_question_mark_and_is_reported() {
    let lost = || Paragraph::new("see page ").span(Span::page_of("nowhere"));
    let section = section().child(lost().id("lost")).footer(lost());
    let layout = arrange(&Document::new().section(section));
    assert_eq!(texts(&layout.pages[0]), ["see page ?", "see page ?"]);
    let problem = |element: Option<&str>| ContentProblem {
        element: element.map(str::to_owned),
        kind: ProblemKind::UnknownLinkTarget {
            id: "nowhere".to_owned(),
        },
    };
    assert_eq!(layout.problems, [problem(Some("lost")), problem(None)]);
}

/// The contents need a second page, which moves everything behind them.
#[test]
fn contents_can_move_the_chapters() {
    let entries = (0..12).fold(section(), |section, _| section.child(page_of("end")));
    let document = Document::new()
        .section(entries)
        .section(section().child(line("End").id("end")));
    let layout = arrange(&document);
    assert_eq!(layout.pages.len(), 3);
    assert!(texts(&layout.pages[0]).iter().all(|text| text == "3"));
}

/// With "9", the text fits on one line and its target is on page 10. With "10",
/// it needs two lines, which pushes the target up to page 9.
#[test]
fn a_number_that_is_never_right_is_reported() {
    let before = (0..8).fold(section(), |section, _| section.child(space(HEIGHT)));
    let number = line("see page ")
        .span(Span::page_of("target"))
        .width(pt(55.0))
        .id("number");
    let unstable = Container::column()
        .height(pt(2.0 * HEIGHT))
        .justify(Justify::End)
        .child(space(2.0).id("target"))
        .child(number)
        .child(space(78.0));
    let document = Document::new()
        .section(before)
        .section(section().child(unstable).footer(page_of("target")));
    let layout = arrange(&document);
    let [problem] = layout.problems.as_slice() else {
        panic!("{:?}", layout.problems)
    };
    assert_eq!(problem.element.as_deref(), Some("number"));
    let ProblemKind::WrongPageNumber { shown, actual } = problem.kind else {
        panic!("{problem}")
    };
    assert_eq!(shown + actual, 19);
    let all: Vec<String> = layout.pages.iter().flat_map(texts).collect();
    assert!(all.contains(&format!("see page {shown}")), "{all:?}");
    assert!(all.contains(&actual.to_string()), "{all:?}");
    assert_eq!(layout, arrange(&document));
}
