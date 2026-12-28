#![allow(clippy::unwrap_used)]

use text::{
    FontFamily, FontStyle, Fonts, Line, LineRun, ShapedText, TextError, TextOptions, TextProblem,
    TextSpan,
};

const WIDE: f32 = 10_000.0;

fn all_scripts() -> Fonts {
    let family = |name: &str, bytes: &'static [u8]| FontFamily::new(name, bytes).unwrap();
    Fonts::new()
        .family(
            family("Inter", fonts::INTER.regular)
                .bold(fonts::INTER.bold)
                .unwrap(),
        )
        .family(family(
            "Arabic",
            include_bytes!("../../../tests/fonts/NotoSansArabic-Regular.ttf"),
        ))
        .family(family(
            "Hebrew",
            include_bytes!("../../../tests/fonts/NotoSansHebrew-Regular.ttf"),
        ))
        .family(family(
            "Devanagari",
            include_bytes!("../../../tests/fonts/NotoSansDevanagari-Regular.ttf"),
        ))
        .family(family(
            "Japanese",
            include_bytes!("../../../tests/fonts/NotoSansJP-Subset.ttf"),
        ))
}

fn span(text: &str) -> TextSpan<'_> {
    TextSpan {
        text,
        family: None,
        style: FontStyle::REGULAR,
        size: 10.0,
    }
}

fn first_line(text: &str, fonts: &Fonts) -> Line {
    ShapedText::new(&[span(text)], fonts, TextOptions::default())
        .and_then(|shaped| shaped.lines(WIDE))
        .unwrap()
        .remove(0)
}

fn font_names(line: &Line, fonts: &Fonts) -> Vec<String> {
    line.runs
        .iter()
        .map(|run| fonts.face(run.font).unwrap().postscript_name().to_owned())
        .collect()
}

fn glyph_ids(run: &LineRun) -> Vec<u16> {
    run.glyphs.iter().map(|glyph| glyph.id).collect()
}

#[test]
fn latin_text_becomes_one_run() {
    let fonts = all_scripts();
    let line = first_line("Total: $1,250.00", &fonts);
    assert_eq!(line.runs.len(), 1);
    assert_eq!(line.runs[0].glyphs.len(), 16);
    assert!((60.0..100.0).contains(&line.width), "{}", line.width);
}

#[test]
fn letters_are_kerned() {
    let fonts = all_scripts();
    let together = first_line("AV", &fonts).width;
    let apart = first_line("A", &fonts).width + first_line("V", &fonts).width;
    assert!(together < apart - 0.1, "{together} and {apart}");
}

#[test]
fn width_grows_with_font_size() {
    let fonts = all_scripts();
    let large = TextSpan {
        size: 20.0,
        ..span("Report")
    };
    let shaped = ShapedText::new(&[large], &fonts, TextOptions::default()).unwrap();
    let doubled = shaped.lines(WIDE).unwrap()[0].width;
    assert!((doubled - 2.0 * first_line("Report", &fonts).width).abs() < 0.01);
}

#[test]
fn missing_characters_come_from_other_families() {
    let fonts = all_scripts();
    assert_eq!(
        font_names(&first_line("Name: नमस्ते", &fonts), &fonts),
        ["Inter-Regular", "NotoSansDevanagari-Regular"]
    );
    assert_eq!(
        font_names(&first_line("東京 Tokyo", &fonts), &fonts)[0],
        "NotoSansJP-Regular"
    );
}

#[test]
fn a_character_without_a_glyph_is_replaced_and_reported() {
    let fonts = all_scripts();
    let shaped = ShapedText::new(&[span("Price ሀ, ሀ")], &fonts, TextOptions::default()).unwrap();
    assert_eq!(
        shaped.problems(),
        [TextProblem::MissingCharacter("ሀ".to_owned())]
    );

    let white_square = glyph_ids(&first_line("\u{25A1}", &fonts).runs[0])[0];
    let line = shaped.lines(WIDE).unwrap().remove(0);
    let shown = line.runs.iter().flat_map(glyph_ids);
    assert_eq!(shown.filter(|&glyph| glyph == white_square).count(), 2);
    assert_eq!(shaped.text(), "Price ሀ, ሀ");
}

#[test]
fn a_font_without_any_replacement_is_an_error() {
    let japanese = include_bytes!("../../../tests/fonts/NotoSansJP-Subset.ttf");
    let fonts = Fonts::new().family(FontFamily::new("Japanese", &japanese[..]).unwrap());
    let result = ShapedText::new(&[span("Z")], &fonts, TextOptions::default());
    assert_eq!(
        result.err(),
        Some(TextError::MissingCharacter("Z".to_owned()))
    );
}

#[test]
fn another_family_without_the_style_helps_out_and_is_reported() {
    let fonts = all_scripts();
    let bold = TextSpan {
        style: FontStyle::BOLD,
        ..span("Bold नमस्ते")
    };
    let shaped = ShapedText::new(&[bold], &fonts, TextOptions::default()).unwrap();
    assert_eq!(
        shaped.problems(),
        [TextProblem::MissingStyle {
            family: "Devanagari".to_owned(),
            style: FontStyle::BOLD
        }]
    );
    assert_eq!(
        font_names(&shaped.lines(WIDE).unwrap()[0], &fonts),
        ["Inter-Bold", "NotoSansDevanagari-Regular"]
    );
}

#[test]
fn devanagari_vowel_signs_move_before_their_consonant() {
    let fonts = all_scripts();
    let consonant = glyph_ids(&first_line("क", &fonts).runs[0]);
    let with_sign = glyph_ids(&first_line("कि", &fonts).runs[0]);
    assert_eq!(with_sign.len(), 2);
    assert_eq!(with_sign[1], consonant[0]);
}

#[test]
fn arabic_letters_join() {
    let fonts = all_scripts();
    let widths: Vec<f32> = first_line("ببب", &fonts).runs[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.advance)
        .filter(|&advance| advance > 0.0)
        .collect();
    let alone = first_line("ب", &fonts).width;

    // The last, middle and first letter each have a form of their own.
    assert_eq!(widths.len(), 3);
    assert!(
        widths[1] < alone && widths[2] < alone,
        "{widths:?}, {alone}"
    );
}

#[test]
fn right_to_left_runs_are_placed_from_the_right() {
    let fonts = all_scripts();
    let line = first_line("שלום 123 עולם", &fonts);
    assert!(line.is_right_to_left);

    let x_of = |text: &str| {
        let offset = "שלום 123 עולם".find(text).unwrap();
        line.runs
            .iter()
            .find(|run| run.range.contains(&offset))
            .unwrap()
            .x
    };
    assert!(x_of("שלום") > x_of("123"));
    assert!(x_of("123") > x_of("עולם"));
}

#[test]
fn right_to_left_words_keep_their_place_inside_a_left_to_right_line() {
    let fonts = all_scripts();
    let line = first_line("Hello שלום world", &fonts);
    assert!(!line.is_right_to_left);
    let positions: Vec<f32> = line.runs.iter().map(|run| run.x).collect();
    assert!(positions.is_sorted(), "{positions:?}");

    let hebrew = line
        .runs
        .iter()
        .find(|run| run.glyphs[0].text_start() > run.range.start);
    assert!(hebrew.is_some(), "no run is reversed");
}

#[test]
fn control_characters_become_spaces() {
    let fonts = all_scripts();
    let shaped = ShapedText::new(&[span("a\tb\u{7}c")], &fonts, TextOptions::default()).unwrap();
    assert_eq!(shaped.text(), "a b c");
}

#[test]
fn invisible_characters_need_no_glyph() {
    let fonts = all_scripts();
    let line = first_line("zero\u{200B}width\u{FEFF}", &fonts);
    assert!((line.width - first_line("zerowidth", &fonts).width).abs() < 0.5);
}

/// Glyph number, advance and offset in units of the font, as `HarfBuzz` gives them.
type Placed = (u16, f32, f32, f32);

#[test]
fn marks_are_placed_as_in_harfbuzz() {
    const UNITS_PER_POINT: f32 = 100.0;

    let cases: [(&str, [Placed; 3]); 3] = [
        (
            "مُّ",
            [
                (370, 0.0, 72.0, 124.0),
                (366, 0.0, 92.0, -76.0),
                (74, 484.0, 0.0, 0.0),
            ],
        ),
        (
            "कूँ",
            [
                (56, 768.0, 0.0, 0.0),
                (35, 0.0, -221.0, 0.0),
                (101, 0.0, -208.0, 0.0),
            ],
        ),
        (
            "שָׁ",
            [
                (79, 0.0, 227.0, 0.0),
                (100, 0.0, 539.0, 0.0),
                (96, 730.0, 0.0, 0.0),
            ],
        ),
    ];
    let fonts = all_scripts();
    for (text, expected) in cases {
        let line = first_line(text, &fonts);
        let glyphs = &line.runs[0].glyphs;
        assert_eq!(glyphs.len(), expected.len(), "{text}");
        for (glyph, (id, advance, x, y)) in glyphs.iter().zip(expected) {
            assert_eq!(glyph.id, id, "{text}");
            let differences = [
                glyph.advance * UNITS_PER_POINT - advance,
                glyph.x_offset * UNITS_PER_POINT - x,
                glyph.y_offset * UNITS_PER_POINT - y,
            ];
            assert!(
                differences.iter().all(|difference| difference.abs() < 0.01),
                "{text}: {glyph:?}"
            );
        }
    }
}

#[test]
fn letters_stay_joined_where_a_word_is_split() {
    let fonts = all_scripts();
    let shaped = ShapedText::new(&[span("محمد")], &fonts, TextOptions::default()).unwrap();
    let ids = |line: &Line| glyph_ids(&line.runs[0]);
    let split: Vec<u16> = shaped.lines(1.0).unwrap().iter().flat_map(ids).collect();
    let mut whole = ids(&shaped.lines(WIDE).unwrap()[0]);
    whole.reverse();
    assert_eq!(split, whole);
}
