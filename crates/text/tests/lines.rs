#![allow(clippy::unwrap_used)]

use text::{FontFamily, FontStyle, Fonts, Line, ShapedText, TextOptions, TextSpan};

const WIDE: f32 = 10_000.0;
const TEXT: &str = "The quick brown fox jumps over the lazy dog and runs into the forest.";

fn test_fonts() -> Fonts {
    let family = |name: &str, bytes: &'static [u8]| FontFamily::new(name, bytes).unwrap();
    Fonts::new()
        .family(family("Inter", fonts::INTER.regular))
        .family(family(
            "Hebrew",
            include_bytes!("../../../tests/fonts/NotoSansHebrew-Regular.ttf"),
        ))
        .family(family(
            "Japanese",
            include_bytes!("../../../tests/fonts/NotoSansJP-Subset.ttf"),
        ))
        .family(family(
            "Thai",
            include_bytes!("../../../tests/fonts/NotoSansThai-Regular.ttf"),
        ))
}

fn span(text: &str, size: f32) -> TextSpan<'_> {
    TextSpan {
        text,
        family: None,
        style: FontStyle::REGULAR,
        size,
    }
}

fn shape<'a>(text: &str, fonts: &'a Fonts) -> ShapedText<'a> {
    ShapedText::new(&[span(text, 10.0)], fonts, TextOptions::default()).unwrap()
}

fn line_text(line: &Line, text: &str) -> String {
    line.runs
        .iter()
        .map(|run| &text[run.range.clone()])
        .collect()
}

fn wrapped(text: &str, width: f32) -> Vec<String> {
    let fonts = test_fonts();
    let shaped = shape(text, &fonts);
    shaped
        .lines(width)
        .unwrap()
        .iter()
        .map(|line| line_text(line, shaped.text()))
        .collect()
}

#[test]
fn lines_fit_and_keep_all_text() {
    let fonts = test_fonts();
    let shaped = shape(TEXT, &fonts);
    for width in [60.0, 100.0, 170.0, 333.0] {
        let lines = shaped.lines(width).unwrap();
        assert!(lines.iter().all(|line| line.width <= width + 0.01));
        let joined: String = lines.iter().map(|line| line_text(line, TEXT)).collect();
        assert_eq!(joined, TEXT);
    }
}

#[test]
fn lines_break_between_words() {
    for line in wrapped(TEXT, 100.0) {
        assert!(line.ends_with(' ') || line.ends_with('.'), "{line:?}");
    }
}

#[test]
fn trailing_spaces_do_not_count_toward_the_width() {
    let fonts = test_fonts();
    let word = shape("word", &fonts).lines(WIDE).unwrap()[0].width;
    let line = &shape("word    ", &fonts).lines(word).unwrap()[0];
    assert!((line.width - word).abs() < 0.01);
    assert!(line.runs.last().unwrap().is_trailing_space);
}

#[test]
fn a_word_wider_than_the_line_is_split() {
    let lines = wrapped("Donaudampfschifffahrt", 40.0);
    assert!(lines.len() > 2, "{lines:?}");
    assert_eq!(lines.concat(), "Donaudampfschifffahrt");
}

/// The glyph of a hyphen in the first font of the tests.
fn hyphen(fonts: &Fonts) -> u16 {
    shape("\u{2010}", fonts).lines(WIDE).unwrap()[0].runs[0].glyphs[0].id
}

#[test]
fn a_soft_hyphen_is_shown_only_at_the_end_of_a_line() {
    const DIVIDED: &str = "hyphen\u{AD}ation";

    let fonts = test_fonts();
    let hyphen = hyphen(&fonts);
    let width = |text| shape(text, &fonts).lines(WIDE).unwrap()[0].width;
    let shaped = shape(DIVIDED, &fonts);
    let ends_with_hyphen = |line: &Line| line.runs[0].glyphs.last().unwrap().id == hyphen;

    let whole = shaped.lines(WIDE).unwrap();
    assert_eq!(whole.len(), 1);
    assert!((whole[0].width - width("hyphenation")).abs() < 0.2);

    let first = width("hyphen\u{2010}");
    let lines = shaped.lines(first + 0.1).unwrap();
    assert_eq!(lines.len(), 2);
    assert!(ends_with_hyphen(&lines[0]) && !ends_with_hyphen(&lines[1]));
    assert!((lines[0].width - first).abs() < 0.2);
    assert_eq!(
        lines[0].runs[0].range,
        0..8,
        "the text keeps the soft hyphen"
    );
    assert!((shaped.min_width() - first).abs() < 0.2);
}

#[test]
fn a_line_without_room_for_the_hyphen_ends_earlier() {
    let fonts = test_fonts();
    let shaped = shape("a hyphen\u{AD}ation", &fonts);
    let width = shape("a hyphen", &fonts).lines(WIDE).unwrap()[0].width;
    let lines = shaped.lines(width + 0.1).unwrap();
    assert_eq!(line_text(&lines[0], shaped.text()), "a ");
    for line in shape("hyphen\u{AD}ation", &fonts).lines(20.0).unwrap() {
        assert!(line.width <= 20.1, "{}", line.width);
    }
}

#[test]
fn a_soft_hyphen_in_arabic_is_on_the_left() {
    let arabic = include_bytes!("../../../tests/fonts/NotoSansArabic-Regular.ttf");
    let family = FontFamily::new("Arabic", arabic.as_slice()).unwrap();
    let fonts = Fonts::new().family(family);
    let shaped = shape("سلام\u{AD}عالم", &fonts);
    let lines = shaped.lines(shaped.min_width()).unwrap();
    assert_eq!(lines.len(), 2);
    let glyphs = &lines[0].runs[0].glyphs;
    assert_eq!(glyphs[0].text_start(), "سلام".len());
    assert!(glyphs[0].advance > 0.0);
}

#[test]
fn a_soft_hyphen_at_the_end_of_the_text_stays_invisible() {
    let fonts = test_fonts();
    let glyphs = |text| {
        shape(text, &fonts).lines(WIDE).unwrap()[0].runs[0]
            .glyphs
            .len()
    };
    assert_eq!(glyphs("end\u{AD}"), 3);
}

#[test]
fn a_line_always_holds_at_least_one_character() {
    assert_eq!(wrapped("abc", 0.0), ["a", "b", "c"]);
}

#[test]
fn line_breaks_in_the_text_are_kept() {
    assert_eq!(
        wrapped("one\ntwo\r\n\nthree", WIDE),
        ["one", "two", "", "three"]
    );
}

#[test]
fn empty_lines_are_as_tall_as_others() {
    let fonts = test_fonts();
    let lines = shape("one\n\ntwo", &fonts).lines(WIDE).unwrap();
    assert!((lines[1].height() - lines[0].height()).abs() < 0.01);
}

#[test]
fn text_without_spaces_breaks_by_its_own_rules() {
    let japanese = wrapped("日本語の文章は、単語の間に空白を入れません。", 60.0);
    assert!(japanese.len() > 2, "{japanese:?}");
    assert!(
        japanese.iter().all(|line| !line.starts_with(['、', '。'])),
        "{japanese:?}"
    );

    let thai = wrapped("ภาษาไทยไม่มีช่องว่างระหว่างคำ", 60.0);
    assert_eq!(thai.concat(), "ภาษาไทยไม่มีช่องว่างระหว่างคำ");
    assert!(thai.len() > 1, "{thai:?}");
}

#[test]
fn min_width_is_the_widest_word() {
    let fonts = test_fonts();
    let widest = shape("elephant", &fonts).lines(WIDE).unwrap()[0].width;
    assert!((shape("an elephant sat", &fonts).min_width() - widest).abs() < 0.1);
}

#[test]
fn justified_lines_fill_the_width() {
    let fonts = test_fonts();
    let shaped = shape(TEXT, &fonts);
    let mut line = shaped.lines(150.0).unwrap().remove(0);
    let natural = line.width;
    line.justify(TEXT, 150.0);

    let glyphs: f32 = line
        .runs
        .iter()
        .filter(|run| !run.is_trailing_space)
        .map(text::LineRun::width)
        .sum();
    assert!(natural < 150.0);
    assert!((glyphs - 150.0).abs() < 0.01, "{glyphs}");
}

#[test]
fn a_single_word_is_not_stretched() {
    let fonts = test_fonts();
    let mut line = shape("word", &fonts).lines(WIDE).unwrap().remove(0);
    let before = line.clone();
    line.justify("word", 500.0);
    assert_eq!(line, before);
}

#[test]
fn trailing_spaces_hang_left_of_right_to_left_lines() {
    let fonts = test_fonts();
    let line = &shape("שלום עולם שלום", &fonts).lines(30.0).unwrap()[0];
    let trailing = line.runs.iter().find(|run| run.is_trailing_space).unwrap();
    let word = line.runs.iter().find(|run| !run.is_trailing_space).unwrap();
    assert!(trailing.x < 0.0);
    assert!(word.x.abs() < 0.01, "{}", word.x);
}

#[test]
fn line_height_is_a_multiple_of_the_font_size() {
    let fonts = test_fonts();
    let options = TextOptions {
        line_height: Some(1.5),
        ..TextOptions::default()
    };
    let shaped = ShapedText::new(&[span("text", 12.0)], &fonts, options).unwrap();
    assert!((shaped.lines(WIDE).unwrap()[0].height() - 18.0).abs() < 0.01);
}

#[test]
fn the_largest_span_sets_the_line_height() {
    let fonts = test_fonts();
    let height = |spans: &[TextSpan]| {
        ShapedText::new(spans, &fonts, TextOptions::default())
            .unwrap()
            .lines(WIDE)
            .unwrap()[0]
            .height()
    };
    let large = height(&[span("large", 30.0)]);
    let mixed = height(&[span("small ", 10.0), span("large", 30.0)]);
    assert!((large - mixed).abs() < 0.01);
}

#[test]
fn measuring_agrees_with_the_lines() {
    let fonts = test_fonts();
    for text in [
        TEXT,
        "",
        "Two\n\nparagraphs",
        "שלום world, שלום",
        "日本語の文章です。",
        "in\u{AD}com\u{AD}pre\u{AD}hen\u{AD}si\u{AD}ble",
    ] {
        let spans = [span(text, 10.0), span(" and a larger end", 17.0)];
        let shaped = ShapedText::new(&spans, &fonts, TextOptions::default()).unwrap();
        for width in [1.0, 25.0, 60.0, 150.0, WIDE] {
            let lines = shaped.lines(width).unwrap();
            let size = shaped.measure(width);
            let widest = lines.iter().map(|line| line.width).fold(0.0, f32::max);
            let height: f32 = lines.iter().map(Line::height).sum();
            assert!((size.width - widest).abs() < 0.01, "{text} at {width}");
            assert!((size.height - height).abs() < 0.01, "{text} at {width}");
            assert_eq!(size.first_baseline, Some(lines[0].above));
        }
    }
}
