#![allow(clippy::unwrap_used)]

use document::{
    Align, Color, Container, Dimension, Document, Heading, PageSize, Paragraph, Position, Section,
    pt,
};
use layout::{LayoutError, Page, PaintItem, PaintedBox, PaintedText, layout};
use text::{FontFamily, Fonts};

/// Each line is 10 points tall, and a page holds ten of them.
const LINE: f32 = 10.0;
const PAGE_HEIGHT: f32 = 100.0;
const MARGIN: f32 = 10.0;

fn pages(section: Section) -> Vec<Page> {
    let family = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    layout(
        &Document::new().section(section),
        &Fonts::new().family(family),
    )
    .unwrap()
    .pages
}

fn page() -> Section {
    Section::new(PageSize::new(pt(220.0), pt(PAGE_HEIGHT + 2.0 * MARGIN))).margin(pt(MARGIN))
}

fn lines(count: usize) -> Paragraph {
    let text: Vec<String> = (1..=count).map(|number| format!("line {number}")).collect();
    Paragraph::new(text.join("\n"))
        .size(pt(LINE))
        .line_height(1.0)
}

fn block(height: f32) -> Container {
    Container::new().height(pt(height)).background(Color::BLACK)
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

fn boxes(page: &Page) -> Vec<&PaintedBox> {
    page.items
        .iter()
        .filter_map(|item| match item {
            PaintItem::Box(painted) => Some(painted),
            _ => None,
        })
        .collect()
}

fn lines_per_page(pages: &[Page]) -> Vec<usize> {
    pages
        .iter()
        .map(|page| texts(page).iter().map(|text| text.runs.len()).sum())
        .collect()
}

fn is_close(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.05
}

#[test]
fn long_text_continues_on_the_next_page() {
    let pages = pages(page().child(lines(25)));
    assert_eq!(lines_per_page(&pages), [10, 10, 5]);

    let first_baselines: Vec<f32> = pages
        .iter()
        .map(|page| texts(page)[0].runs[0].baseline)
        .collect();
    assert!(
        first_baselines
            .iter()
            .all(|&baseline| is_close(baseline, first_baselines[0]))
    );
}

fn assert_all_pages_look_the_same(pages: &[Page], size: f32) {
    for (index, page) in pages.iter().enumerate() {
        let baselines: Vec<f32> = texts(page)
            .iter()
            .flat_map(|text| text.runs.iter().map(|run| run.baseline))
            .collect();
        assert_eq!(baselines.len(), 1, "page {} with {size} points", index + 1);
        assert!(
            (baselines[0] - MARGIN).abs() < 2.0 * LINE,
            "page {} with {size} points: {}",
            index + 1,
            baselines[0]
        );
    }
}

/// Positions far down in a document are not exact, and pages with an odd height
/// start at such positions.
#[test]
fn every_page_of_a_long_document_starts_at_its_top() {
    const PAGES: usize = 1200;
    for size in [
        283.464_57,
        595.275_6,
        728.504,
        841.889_8,
        1_190.551_1,
        5000.1,
    ] {
        let page = PageSize::new(pt(220.0), pt(size + 2.0 * MARGIN));
        let section = (0..PAGES).fold(Section::new(page).margin(pt(MARGIN)), |section, _| {
            section.child(lines(1).break_before(true))
        });
        let pages = pages(section);
        assert_eq!(pages.len(), PAGES, "{size} points");
        assert_all_pages_look_the_same(&pages, size);
    }
}

#[test]
fn no_line_of_a_long_document_is_below_its_page() {
    const HEIGHT: f32 = 728.504;
    let page = PageSize::new(pt(220.0), pt(HEIGHT + 2.0 * MARGIN));
    let section = (0..700).fold(Section::new(page).margin(pt(MARGIN)), |section, _| {
        section.child(lines(60))
    });
    let document = Document::new().section(section);
    let family = FontFamily::new("Inter", fonts::INTER.regular).unwrap();
    let layout = layout(&document, &Fonts::new().family(family)).unwrap();
    assert_eq!(layout.problems, []);
    assert_eq!(lines_per_page(&layout.pages).iter().sum::<usize>(), 42_000);
    for (index, page) in layout.pages.iter().enumerate() {
        for run in texts(page).iter().flat_map(|text| &text.runs) {
            assert!(
                (MARGIN..MARGIN + HEIGHT).contains(&run.baseline),
                "page {}: {}",
                index + 1,
                run.baseline
            );
        }
    }
}

#[test]
fn parts_of_a_text_share_an_id() {
    let pages = pages(page().child(lines(15)).child(lines(2)));
    let ids: Vec<_> = pages.iter().flat_map(texts).map(|text| text.tag).collect();
    assert_eq!(ids[0], ids[1]);
    assert_ne!(ids[1], ids[2]);
}

#[test]
fn a_single_line_is_never_left_alone() {
    let one_too_many = pages(page().child(lines(11)));
    assert_eq!(lines_per_page(&one_too_many), [9, 2]);

    let room_for_one = pages(page().child(block(90.0)).child(lines(5)));
    assert_eq!(lines_per_page(&room_for_one), [0, 5]);

    let three_lines = pages(page().child(block(80.0)).child(lines(3)));
    assert_eq!(lines_per_page(&three_lines), [0, 3]);
}

#[test]
fn content_below_a_moved_block_follows_it() {
    let pages = pages(
        page()
            .child(block(70.0))
            .child(block(50.0))
            .child(block(20.0)),
    );
    let tops: Vec<Vec<f32>> = pages
        .iter()
        .map(|page| {
            boxes(page)
                .iter()
                .map(|found| found.rect.y - MARGIN)
                .collect()
        })
        .collect();
    assert_eq!(tops, [vec![0.0], vec![0.0, 50.0]]);
}

#[test]
fn a_box_around_split_content_is_drawn_on_each_page() {
    let boxed = Container::new()
        .border(pt(5.0), Color::BLACK)
        .radius(pt(8.0))
        .child(lines(22));
    let pages = pages(page().child(boxed));
    assert_eq!(pages.len(), 3);

    let content = PAGE_HEIGHT + MARGIN;
    let [first, middle, last] = [0, 1, 2].map(|index| *boxes(&pages[index])[0]);
    assert!(is_close(first.rect.y, MARGIN));
    assert!(first.rect.y + first.rect.height > content);
    assert!(middle.rect.y < MARGIN && middle.rect.y + middle.rect.height > content);
    assert!(last.rect.y < MARGIN && last.rect.y + last.rect.height < content);
    for part in [first, middle, last] {
        let visible = part.visible.unwrap();
        assert!(visible.y >= MARGIN - 0.05 && visible.y + visible.height <= content + 0.05);
    }
}

#[test]
fn blocks_can_be_kept_together() {
    let group = |keep| {
        Container::new()
            .keep_together(keep)
            .child(lines(3))
            .child(lines(3))
    };
    let split = pages(page().child(block(60.0)).child(group(false)));
    let whole = pages(page().child(block(60.0)).child(group(true)));
    assert_eq!(lines_per_page(&split), [3, 3]);
    assert_eq!(lines_per_page(&whole), [0, 6]);
}

#[test]
fn a_group_that_is_too_tall_for_a_page_is_split_anyway() {
    let group = Container::new().keep_together(true).child(lines(15));
    assert_eq!(lines_per_page(&pages(page().child(group))), [10, 5]);
}

#[test]
fn a_heading_stays_with_the_text_after_it() {
    let heading = || Heading::new("Title").size(pt(LINE)).line_height(1.0);
    let fits = pages(page().child(block(70.0)).child(heading()).child(lines(5)));
    assert_eq!(lines_per_page(&fits), [3, 3]);

    let moves = pages(page().child(block(80.0)).child(heading()).child(lines(5)));
    assert_eq!(lines_per_page(&moves), [0, 6]);

    let two = page()
        .child(block(70.0))
        .child(heading())
        .child(heading())
        .child(lines(5));
    assert_eq!(lines_per_page(&pages(two)), [0, 7]);
}

#[test]
fn a_block_can_start_a_new_page() {
    let pages = pages(
        page()
            .child(lines(1).break_before(true))
            .child(lines(1))
            .child(lines(2).break_before(true)),
    );
    assert_eq!(lines_per_page(&pages), [2, 2]);
}

#[test]
fn the_first_component_does_not_leave_an_empty_page() {
    let first = Container::new()
        .margin(pt(5.0))
        .padding(pt(5.0))
        .child(lines(1).break_before(true));
    assert_eq!(lines_per_page(&pages(page().child(first))), [1]);
}

#[test]
fn columns_of_a_row_break_independently() {
    let row = Container::row()
        .align(Align::Start)
        .child(lines(12))
        .child(lines(4))
        .child(lines(12));
    let pages = pages(page().child(row).child(lines(2)));
    assert_eq!(lines_per_page(&pages), [24, 6]);

    let last = texts(&pages[1]).last().unwrap().runs[0].baseline;
    let row_end = texts(&pages[1])[0].runs[1].baseline;
    assert!(is_close(last, row_end + LINE));
}

#[test]
fn boxes_in_a_row_stay_equally_tall_after_a_break() {
    let cell = |content| Container::new().background(Color::BLACK).child(content);
    let row = Container::row()
        .child(cell(lines(11)))
        .child(cell(lines(1)));
    let pages = pages(page().child(row));
    let bottoms: Vec<f32> = boxes(&pages[1])
        .iter()
        .map(|found| found.rect.y + found.rect.height)
        .collect();
    assert_eq!(bottoms.len(), 2);
    assert!(is_close(bottoms[0], bottoms[1]), "{bottoms:?}");
}

#[test]
fn absolute_blocks_follow_the_block_they_belong_to() {
    let badge = |container: Container| container.position(Position::Absolute).width(pt(5.0));
    let card = Container::new()
        .position(Position::Relative)
        .child(lines(4))
        .child(badge(block(5.0)).top(pt(1.0)))
        .child(badge(block(5.0)).bottom(pt(2.0)));
    let pages = pages(page().child(block(90.0)).child(card));
    let tops: Vec<f32> = boxes(&pages[1])
        .iter()
        .map(|found| found.rect.y - MARGIN)
        .collect();
    assert_eq!(boxes(&pages[0]).len(), 1);
    assert!(
        is_close(tops[0], 1.0) && is_close(tops[1], 33.0),
        "{tops:?}"
    );
}

#[test]
fn absolute_blocks_reach_into_the_margins() {
    let strip = block(PAGE_HEIGHT + 2.0 * MARGIN)
        .position(Position::Absolute)
        .top(pt(-MARGIN))
        .left(pt(-MARGIN))
        .width(pt(5.0));
    let note = lines(1).position(Position::Absolute).bottom(pt(-LINE));
    let pages = pages(page().child(strip).child(note));
    assert_eq!(pages.len(), 1);

    let strip = boxes(&pages[0])[0];
    assert_eq!(strip.visible, None);
    assert!(is_close(strip.rect.y, 0.0), "{:?}", strip.rect);
    let baseline = texts(&pages[0])[0].runs[0].baseline;
    assert!(baseline > MARGIN + PAGE_HEIGHT, "{baseline}");
}

#[test]
fn absolute_blocks_between_two_edges_continue_with_their_parent() {
    let cover = block(0.0)
        .height(Dimension::Auto)
        .position(Position::Absolute)
        .top(pt(0.0))
        .bottom(pt(0.0))
        .width(pt(5.0));
    let parent = Container::new()
        .position(Position::Relative)
        .child(cover)
        .child(lines(12));
    let pages = pages(page().child(parent));
    let heights: Vec<f32> = pages
        .iter()
        .map(|page| boxes(page)[0].visible.unwrap().height)
        .collect();
    assert_eq!(heights, [100.0, 20.0]);
}

#[test]
fn a_block_taller_than_a_page_is_cut() {
    let pages = pages(page().child(block(250.0)));
    let heights: Vec<f32> = pages
        .iter()
        .map(|page| boxes(page)[0].visible.unwrap().height)
        .collect();
    assert_eq!(heights, [100.0, 100.0, 50.0]);
}

#[test]
fn no_text_is_lost_or_cut_whatever_comes_before_it() {
    for space in 0..100_u8 {
        let section = page()
            .child(Container::new().height(pt(f32::from(space))))
            .child(lines(7))
            .child(Container::row().child(lines(13)).child(lines(3)))
            .child(Container::new().padding(pt(4.0)).child(lines(9)));
        let pages = pages(section);
        assert_eq!(lines_per_page(&pages).iter().sum::<usize>(), 32);
        for run in pages.iter().flat_map(texts).flat_map(|text| &text.runs) {
            let is_inside = (MARGIN + 5.0..MARGIN + PAGE_HEIGHT).contains(&run.baseline);
            assert!(is_inside, "{space}: {}", run.baseline);
        }
    }
}

#[test]
fn an_endless_document_is_an_error() {
    let section = page().child(block(1.0e9));
    let result = layout(&Document::new().section(section), &Fonts::new());
    assert_eq!(result, Err(LayoutError::TooManyPages { limit: 100_000 }));
}
