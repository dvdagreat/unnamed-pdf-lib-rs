#![allow(clippy::unwrap_used)]

use document::{
    Color, Container, Document, Edges, List, ListItem, ListMarker, PageSize, Paragraph, Section,
    Table, TextStyle, pt,
};
use layout::{Layout, ListNumbering, Page, PaintItem, PaintedBox, PaintedText, TagKind, layout};
use text::{FontFamily, Fonts};

const LINE: f32 = 10.0;
const MARGIN: f32 = 10.0;
const WIDTH: f32 = 200.0;
const HEIGHT: f32 = 100.0;

fn fonts() -> Fonts {
    let hebrew = include_bytes!("../../../tests/fonts/NotoSansHebrew-Regular.ttf");
    Fonts::new()
        .family(
            FontFamily::new("Inter", fonts::INTER.regular)
                .and_then(|family| family.bold(fonts::INTER.bold))
                .unwrap(),
        )
        .family(FontFamily::new("Hebrew", hebrew.as_slice()).unwrap())
}

fn section() -> Section {
    let size = PageSize::new(pt(WIDTH + 2.0 * MARGIN), pt(HEIGHT + 2.0 * MARGIN));
    Section::new(size).margin(pt(MARGIN))
}

fn arrange(section: Section) -> Layout {
    let document = Document::new().section(section).text_style(TextStyle {
        size: Some(pt(LINE)),
        ..TextStyle::default()
    });
    layout(&document, &fonts()).unwrap()
}

fn texts(page: &Page) -> Vec<&PaintedText> {
    page.items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

fn words(page: &Page) -> Vec<&str> {
    texts(page).iter().map(|text| &*text.text).collect()
}

fn boxes(page: &Page) -> Vec<&PaintedBox> {
    page.items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted),
            _ => None,
        })
        .collect()
}

fn kinds(layout: &Layout) -> Vec<TagKind> {
    layout
        .tags
        .iter()
        .map(|(_, tag)| tag.kind.clone())
        .collect()
}

#[test]
fn numbers_end_at_the_same_place_and_share_the_baseline() {
    let layout = arrange(section().child(List::numbered(["a", "b", "c"]).start(8)));
    let texts = texts(&layout.pages[0]);
    let labels: Vec<_> = texts.iter().step_by(2).collect();
    let contents: Vec<_> = texts.iter().skip(1).step_by(2).collect();
    assert_eq!(words(&layout.pages[0]), ["8.", "a", "9.", "b", "10.", "c"]);

    let end = |text: &PaintedText| {
        let run = &text.runs[0];
        run.x + run.glyphs.iter().map(|glyph| glyph.advance).sum::<f32>()
    };
    for (label, content) in labels.iter().zip(&contents) {
        assert!((end(label) - end(labels[0])).abs() < 0.01);
        assert!((label.runs[0].baseline - content.runs[0].baseline).abs() < 0.01);
        assert!((content.runs[0].x - contents[0].runs[0].x).abs() < 0.01);
        assert!(end(label) < content.runs[0].x);
    }
    assert!((labels[2].runs[0].x - MARGIN).abs() < 0.5);
}

#[test]
fn bullets_change_with_the_depth() {
    let square = List::new(["c"]);
    let circle = List::new([ListItem::from("b").child(square)]);
    let disc = List::new([ListItem::from("a").child(circle)]);
    let layout = arrange(section().child(disc));
    let boxes = boxes(&layout.pages[0]);
    let looks: Vec<_> = boxes
        .iter()
        .map(|bullet| (bullet.background.is_some(), bullet.radii.is_square()))
        .collect();
    assert_eq!(looks, [(true, false), (false, false), (true, true)]);
    assert!(boxes[0].rect.x < boxes[1].rect.x && boxes[1].rect.x < boxes[2].rect.x);

    let numberings: Vec<_> = kinds(&layout)
        .into_iter()
        .filter_map(|kind| match kind {
            TagKind::List(numbering) => Some(numbering),
            _ => None,
        })
        .collect();
    assert_eq!(
        numberings,
        [
            ListNumbering::Disc,
            ListNumbering::Circle,
            ListNumbering::Square
        ]
    );
}

#[test]
fn a_marker_has_the_look_of_the_text_unless_it_has_its_own() {
    let red = Color::rgb(255, 0, 0);
    let blue = Color::rgb(0, 0, 255);
    let colored = |color| TextStyle {
        color: Some(color),
        ..TextStyle::default()
    };
    let color_of_bullet = |list| boxes(&arrange(section().child(list)).pages[0])[0].background;
    let list = List::new(["a"]).text_style(colored(red));
    assert_eq!(color_of_bullet(list.clone()), Some(red));
    assert_eq!(
        color_of_bullet(list.marker_style(colored(blue))),
        Some(blue)
    );
}

#[test]
fn an_item_can_have_its_own_marker_or_none() {
    let list = List::numbered(["a"])
        .item(ListItem::from("b").marker(ListMarker::Text("*".to_owned())))
        .item(ListItem::from("c").marker(ListMarker::None))
        .item("d");
    let layout = arrange(section().child(list));
    assert_eq!(
        words(&layout.pages[0]),
        ["1.", "a", "*", "b", "c", "4.", "d"]
    );
}

#[test]
fn lists_in_right_to_left_scripts_have_markers_on_the_right() {
    let layout = arrange(section().child(List::numbered(["שלום"])));
    let texts = texts(&layout.pages[0]);
    assert!(texts[0].runs[0].x > texts[1].runs[0].x);
    assert!(texts[0].runs[0].x < MARGIN + WIDTH);
}

#[test]
fn the_indent_and_the_gap_can_be_set() {
    let list = List::new(["a", "b"]).indent(pt(50.0)).gap(pt(7.0));
    let layout = arrange(section().child(list));
    let texts = texts(&layout.pages[0]);
    assert!((texts[0].runs[0].x - MARGIN - 50.0).abs() < 1.0);

    let without_gap = arrange(section().child(List::new(["a", "b"])));
    let without_gap = self::texts(&without_gap.pages[0]);
    let distance = |texts: &[&PaintedText]| texts[1].runs[0].baseline - texts[0].runs[0].baseline;
    assert!((distance(&texts) - distance(&without_gap) - 7.0).abs() < 0.01);
}

#[test]
fn a_marker_stays_with_its_first_line() {
    for offset in 0..200 {
        let filler = Container::new().height(pt(f32::from(u8::try_from(offset).unwrap()) / 2.0));
        let boxed = Container::new()
            .padding(Edges::all(pt(3.0)))
            .child(Paragraph::new("content content ".repeat(12)));
        let list = List::numbered([ListItem::new(boxed)]);
        let layout = arrange(section().child(filler).child(list));
        let page = layout
            .pages
            .iter()
            .find(|page| words(page).contains(&"1."))
            .unwrap();
        let texts = texts(page);
        assert_eq!(texts[0].text.as_ref(), "1.");
        let (label, line) = (&texts[0].runs[0], &texts[1].runs[0]);
        assert_eq!(line.range.start, 0, "offset {offset}");
        assert!((label.baseline - line.baseline).abs() < 0.01);
    }
}

#[test]
fn an_item_without_text_has_its_marker_at_the_top() {
    let block = Container::new().height(pt(40.0)).background(Color::BLACK);
    let layout = arrange(section().child(List::new([ListItem::new(block)])));
    let boxes = boxes(&layout.pages[0]);
    let bullet = boxes
        .iter()
        .find(|painted| painted.rect.width < 10.0)
        .unwrap();
    assert!(bullet.rect.y > MARGIN && bullet.rect.y < MARGIN + LINE);

    let empty = arrange(section().child(List::new([ListItem::default()])));
    assert_eq!(self::boxes(&empty.pages[0]).len(), 1);
    let nothing = arrange(section().child(List::default()));
    assert_eq!(nothing.pages[0].items, []);
}

#[test]
fn items_without_text_have_room_for_their_marker() {
    let list = List::new([ListItem::default(), ListItem::default()]).gap(pt(0.0));
    let layout = arrange(section().child(list));
    let bullets = boxes(&layout.pages[0]);
    let distance = bullets[1].rect.y - bullets[0].rect.y;
    assert!((distance - LINE).abs() < 5.0, "{distance}");
}

#[test]
fn a_large_marker_is_on_the_page_of_its_line() {
    let large = TextStyle {
        size: Some(pt(3.0 * LINE)),
        ..TextStyle::default()
    };
    let list = List::new([ListItem::new(Paragraph::new("text"))])
        .marker(ListMarker::Number)
        .marker_style(large);
    let second = Container::new().break_before(true).child(list);
    let layout = arrange(section().child(Paragraph::new("first")).child(second));
    assert_eq!(words(&layout.pages[1]), ["1.", "text"]);
}

#[test]
fn screen_readers_get_each_item_with_its_label() {
    let layout = arrange(section().child(List::numbered(["a", "b"])));
    let item = [
        TagKind::ListItem,
        TagKind::ListLabel,
        TagKind::ListBody,
        TagKind::Paragraph,
    ];
    let expected: Vec<TagKind> = [TagKind::List(ListNumbering::Decimal)]
        .into_iter()
        .chain(item.clone())
        .chain(item)
        .collect();
    assert_eq!(kinds(&layout), expected);
}

#[test]
fn a_list_in_a_repeated_table_header_is_read_once() {
    let header = Container::new().child(List::numbered(["Name"]));
    let rows = (0..12).fold(Table::new().header([header]), |table, _| {
        table.row([Container::new().child(Paragraph::new("x"))])
    });
    let layout = arrange(section().child(rows));
    let tags: Vec<bool> = layout
        .pages
        .iter()
        .flat_map(texts)
        .filter(|text| &*text.text == "1.")
        .map(|text| text.tag.is_some())
        .collect();
    assert!(tags.len() > 1);
    assert_eq!(tags.iter().filter(|&&is_read| is_read).count(), 1);
    assert!(tags[0]);
}
