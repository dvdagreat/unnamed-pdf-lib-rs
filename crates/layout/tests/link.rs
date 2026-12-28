#![allow(clippy::unwrap_used)]

use document::{
    Color, Container, Document, Heading, Layer, Link, List, ListItem, PageSize, Paragraph, Section,
    Span, Table, Watermark, pt,
};
use layout::{Layout, Page, PaintItem, PaintedLink, ProblemKind, TagKind, layout};
use text::{FontFamily, Fonts};

const URL: &str = "https://example.com";
const MARGIN: f32 = 10.0;

fn section() -> Section {
    Section::new(PageSize::new(pt(220.0), pt(120.0))).margin(pt(MARGIN))
}

fn arrange(document: &Document) -> Layout {
    let inter = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    layout(document, &Fonts::new().family(inter)).unwrap()
}

fn arrange_section(section: Section) -> Layout {
    arrange(&Document::new().section(section))
}

fn links(page: &Page) -> Vec<&PaintedLink> {
    page.items
        .iter()
        .flat_map(|item| match item {
            PaintItem::Text(text) => text.links.iter().collect(),
            PaintItem::Link(link) => vec![link],
            _ => Vec::new(),
        })
        .collect()
}

fn problems(layout: &Layout) -> Vec<(Option<&str>, &ProblemKind)> {
    layout
        .problems
        .iter()
        .map(|found| (found.element.as_deref(), &found.kind))
        .collect()
}

#[test]
fn text_can_be_clicked_where_it_is() {
    let paragraph = Paragraph::new("Read ").span(Span::new("this page").link(URL));
    let layout = arrange_section(section().child(paragraph));
    let links = links(&layout.pages[0]);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].target, Link::Url(URL.to_owned()));
    assert_eq!(links[0].description, "this page");

    let PaintItem::Text(text) = &layout.pages[0].items[0] else {
        unreachable!()
    };
    let run = text.runs.iter().find(|run| run.link.is_some()).unwrap();
    assert!((links[0].rect.x - run.x).abs() < 0.01);
    assert!(links[0].rect.y < run.baseline);
    assert!(links[0].rect.y + links[0].rect.height > run.baseline);
}

#[test]
fn a_heading_can_lead_to_another_component() {
    let heading = Heading::new("See ").span(Span::new("the end").link("#end"));
    let end = Paragraph::new("End").id("end");
    let layout = arrange_section(section().child(heading).child(end));
    assert_eq!(problems(&layout), []);
    assert_eq!(links(&layout.pages[0]).len(), 1);
    let leads_here = |item: &PaintItem| matches!(item, PaintItem::LinkTarget { .. });
    assert!(layout.pages[0].items.iter().any(leads_here));
}

#[test]
fn a_link_with_several_styles_is_one_link() {
    let paragraph = Paragraph::new(Span::new("one ").link(URL))
        .span(Span::new("two").bold(true).link(URL))
        .span(Span::new(" three").link("https://example.org"));
    let layout = arrange_section(section().child(paragraph));
    let descriptions: Vec<_> = links(&layout.pages[0])
        .iter()
        .map(|link| link.description.as_str())
        .collect();
    assert_eq!(descriptions, ["one two", " three"]);
}

#[test]
fn a_link_on_two_lines_has_two_areas_and_one_tag() {
    let text = "a rather long link that needs more than one line in total";
    let layout = arrange_section(section().child(Paragraph::new(text).link(URL)));
    let links = links(&layout.pages[0]);
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].tag, links[1].tag);
    assert!(links[0].rect.y < links[1].rect.y);
}

#[test]
fn a_linked_box_can_be_clicked_on_each_page() {
    let tall = Container::new()
        .link(URL)
        .child(Paragraph::new("line\n".repeat(12)));
    let layout = arrange_section(section().child(tall));
    assert_eq!(layout.pages.len(), 2);
    for page in &layout.pages {
        let links = links(page);
        assert_eq!(links.len(), 1);
        assert!(links[0].rect.y >= MARGIN - 0.01);
        assert!(links[0].rect.y + links[0].rect.height <= 110.01);
    }
}

#[test]
fn everything_in_a_linked_box_belongs_to_the_link() {
    let button = Container::new().link(URL).child(Paragraph::new("Buy"));
    let layout = arrange_section(section().child(button));
    let tags: Vec<_> = layout.tags.iter().collect();
    assert_eq!(tags[0].1.kind, TagKind::Link);
    assert_eq!(tags[1].1.kind, TagKind::Paragraph);
    assert_eq!(tags[1].1.parent, Some(tags[0].0));
}

#[test]
fn links_can_lead_to_a_later_page() {
    let section = section()
        .child(Paragraph::new("Go").link("#end"))
        .child(Heading::new("Unused").id("unused"))
        .child(Heading::new("End").id("end").break_before(true));
    let layout = arrange_section(section);
    let targets = |page: &Page| -> Vec<(String, f32)> {
        page.items
            .iter()
            .filter_map(|item| match item {
                PaintItem::LinkTarget { id, y, .. } => Some((id.clone(), *y)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(targets(&layout.pages[0]), []);
    assert_eq!(targets(&layout.pages[1]), [("end".to_owned(), MARGIN)]);
    assert_eq!(links(&layout.pages[0]).len(), 1);
}

#[test]
fn links_lead_to_and_from_table_cells_and_list_items() {
    let box_with = |id: &str, link: &str| {
        let container = Container::new().id(id).link(link);
        container.child(Paragraph::new("text"))
    };
    let section = section()
        .child(Table::new().row([box_with("cell", "#item")]))
        .child(List::new([ListItem::new(box_with("item", "#cell"))]));
    let layout = arrange_section(section);
    assert_eq!(problems(&layout), []);
    assert_eq!(links(&layout.pages[0]).len(), 2);
    let is_target = |item: &&PaintItem| matches!(item, PaintItem::LinkTarget { .. });
    assert_eq!(layout.pages[0].items.iter().filter(is_target).count(), 2);

    let lost = Table::new().row([box_with("cell", "#nowhere")]);
    let layout = arrange_section(Section::new(PageSize::A6).child(lost));
    let id = "nowhere".to_owned();
    assert_eq!(
        problems(&layout),
        [(Some("cell"), &ProblemKind::UnknownLinkTarget { id })]
    );
}

#[test]
fn links_that_cannot_work_are_reported_and_left_out() {
    let document = Document::new()
        .section(
            section()
                .child(Paragraph::new("Lost").link("#nowhere").id("lost"))
                .layer(Layer::new("top").child(Container::new().link("javascript:alert(1)")))
                .footer(Paragraph::new(Span::new("x").link(""))),
        )
        .watermark(Watermark::new(Paragraph::new("w").link("#gone")));
    let layout = arrange(&document);
    let unknown = |id: &str| ProblemKind::UnknownLinkTarget { id: id.to_owned() };
    let bad = |url: &str| ProblemKind::UnsafeLink {
        url: url.to_owned(),
    };
    assert_eq!(
        problems(&layout),
        [
            (Some("lost"), &unknown("nowhere")),
            (None, &bad("javascript:alert(1)")),
            (None, &bad("")),
            (None, &unknown("gone")),
        ]
    );
    assert_eq!(links(&layout.pages[0]), Vec::<&PaintedLink>::new());
}

#[test]
fn links_in_a_footer_work_on_every_page() {
    let section = section()
        .child(Paragraph::new("one"))
        .child(Paragraph::new("two").break_before(true))
        .footer(Paragraph::new("Home").link(URL));
    let layout = arrange_section(section);
    assert!(layout.pages.iter().all(|page| links(page).len() == 1));
}

#[test]
fn many_kinds_of_components_keep_their_own_links() {
    let table = Table::new().link("https://a.example").row([
        Container::new()
            .link("https://b.example")
            .child(Paragraph::new("b")),
        Container::new().child(Paragraph::new("c").link("https://c.example")),
        Container::new()
            .link("https://d.example")
            .child(Container::new().height(pt(5.0)).background(Color::BLACK)),
    ]);
    let layout = arrange_section(section().child(table));
    let mut found: Vec<(String, f32)> = links(&layout.pages[0])
        .iter()
        .map(|link| (link.target.to_string(), link.rect.x))
        .collect();
    found.sort_by(|left, right| left.0.cmp(&right.0));
    let targets: Vec<&str> = found.iter().map(|(target, _)| target.as_str()).collect();
    assert_eq!(
        targets,
        [
            "https://a.example",
            "https://b.example",
            "https://c.example",
            "https://d.example"
        ]
    );
    assert!(found[1].1 < found[2].1 && found[2].1 < found[3].1);
}
