#![allow(clippy::unwrap_used)]

use document::{
    Color, Container, Document, Edges, PageSize, Paragraph, Position, Section, Watermark, pt,
};
use layout::{ContentProblem, Layout, LayoutError, PaintItem, ProblemKind, layout};
use text::{FontFamily, Fonts};

const LINE: f32 = 10.0;

fn fonts() -> Fonts {
    Fonts::new().family(FontFamily::new("Inter", fonts::INTER.regular).unwrap())
}

fn arrange(document: &Document) -> Layout {
    layout(document, &fonts()).unwrap()
}

fn problems(section: Section) -> Vec<ContentProblem> {
    arrange(&Document::new().section(section)).problems
}

fn page() -> Section {
    Section::new(PageSize::new(pt(220.0), pt(320.0))).margin(pt(10.0))
}

fn lines(count: usize) -> Paragraph {
    Paragraph::new(vec!["line"; count].join("\n"))
        .size(pt(LINE))
        .line_height(1.0)
}

fn assert_excess(problem: &ContentProblem, element: &str, expected: f32) {
    let (ProblemKind::TooTall { excess }
    | ProblemKind::TooWide { excess }
    | ProblemKind::PastPageEnd { excess }) = problem.kind
    else {
        unreachable!("{problem} is not about size");
    };
    assert_eq!(problem.element.as_deref(), Some(element));
    assert!((excess - expected).abs() < 0.05, "{excess}");
}

#[test]
fn content_that_fits_gives_no_problems() {
    let section = page()
        .header(lines(1))
        .child(
            Container::new()
                .height(pt(50.0))
                .padding(pt(5.0))
                .child(lines(4)),
        )
        .child(Container::new().min_height(pt(10.0)).child(lines(8)))
        .child(lines(60));
    assert_eq!(problems(section), []);
}

#[test]
fn a_static_element_grows_over_what_follows() {
    let name = lines(5).height(pt(30.0)).id("name");
    let result = arrange(&Document::new().section(page().child(name).child(lines(1).id("next"))));

    assert_eq!(result.problems.len(), 1);
    assert_excess(&result.problems[0], "name", 20.0);
    assert!(matches!(
        result.problems[0].kind,
        ProblemKind::TooTall { .. }
    ));

    let baselines: Vec<Vec<f32>> = result.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Text(text) => Some(text.runs.iter().map(|run| run.baseline).collect()),
            _ => None,
        })
        .collect();
    assert_eq!(baselines[0].len(), 5, "all lines are drawn");
    assert!(
        (baselines[1][0] - baselines[0][3]).abs() < 0.05,
        "the next element stays in place"
    );
}

#[test]
fn a_flowing_element_moves_what_follows() {
    let section = page()
        .child(lines(5).min_height(pt(30.0)).id("name"))
        .child(lines(1));
    assert_eq!(problems(section), []);
}

#[test]
fn a_problem_names_the_nearest_element_with_an_id() {
    let inner = Container::new().height(pt(10.0)).child(lines(2));
    let section = page().child(Container::new().id("card").child(inner));
    assert_excess(&problems(section)[0], "card", 10.0);

    let unnamed = page().child(lines(2).height(pt(10.0)));
    assert_eq!(problems(unnamed)[0].element, None);
}

#[test]
fn content_wider_than_its_box_is_reported() {
    let wide = Container::new().width(pt(120.0)).height(pt(5.0));
    let section = page()
        .child(Container::new().width(pt(100.0)).id("column").child(wide))
        .child(Container::new().width(pt(230.0)).height(pt(5.0)).id("page"));
    let found = problems(section);
    assert_excess(&found[0], "column", 20.0);
    assert_excess(&found[1], "page", 30.0);
    assert!(
        found
            .iter()
            .all(|problem| matches!(problem.kind, ProblemKind::TooWide { .. }))
    );
}

#[test]
fn an_absolute_element_that_leaves_the_page_is_reported() {
    let note = |count| {
        lines(count)
            .position(Position::Absolute)
            .top(pt(290.0))
            .id("note")
    };
    assert_eq!(problems(page().child(note(2))), []);
    let found = problems(page().child(note(4)));
    assert_eq!(found.len(), 1);
    assert_excess(&found[0], "note", 20.0);
}

#[test]
fn a_header_that_leaves_a_sliver_covers_the_content_too() {
    let covers = |height: f32| {
        let header = Container::new().height(pt(height)).id("header");
        let section = page().header(header).child(Paragraph::new("content"));
        !problems(section).is_empty()
    };
    assert!(!covers(150.0));
    assert!(covers(305.0));
}

#[test]
fn a_component_very_far_down_is_an_error() {
    let far = Container::new().position(Position::Relative).top(pt(1e30));
    let section = page().child(far.height(pt(1.0)).background(Color::BLACK));
    let result = layout(&Document::new().section(section), &fonts());
    let error = result.map(|layout| layout.pages.len()).unwrap_err();
    assert!(matches!(error, LayoutError::TooManyPages { .. }));
}

#[test]
fn a_header_that_leaves_no_room_covers_the_content() {
    let section = page()
        .header(lines(40).id("header"))
        .child(Paragraph::new("content"));
    let result = arrange(&Document::new().section(section));
    assert_eq!(
        result.problems,
        [ContentProblem {
            element: Some("header".to_owned()),
            kind: ProblemKind::CoversContent
        }]
    );
    assert!((result.pages[0].content.height - 300.0).abs() < 0.05);
}

#[test]
fn characters_that_no_font_has_are_reported_once() {
    let document = Document::new()
        .watermark(Watermark::new(Paragraph::new("ሀ")))
        .section(
            page()
                .footer(Paragraph::new("ሀ").id("footer"))
                .child(lines(70))
                .child(Paragraph::new("ሀ and ሀ").id("customer")),
        );
    let names: Vec<Option<String>> = arrange(&document)
        .problems
        .into_iter()
        .map(|problem| problem.element)
        .collect();
    assert_eq!(
        names,
        [Some("footer".to_owned()), Some("customer".to_owned()), None]
    );
}

#[test]
fn problems_can_be_shown_to_people() {
    let section = page().child(
        Container::new()
            .height(pt(10.0))
            .margin(Edges::ZERO)
            .id("total")
            .child(lines(3)),
    );
    assert_eq!(
        problems(section)[0].to_string(),
        "`total`: the content is 20.0 pt taller than its box"
    );
}
