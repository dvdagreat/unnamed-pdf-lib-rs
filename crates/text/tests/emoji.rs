#![allow(clippy::unwrap_used)]

use drawing::{Color, Paint, Shape};
use text::{
    FontFace, FontFamily, FontStyle, Fonts, ShapedText, TextOptions, TextProblem, TextSpan,
};

fn inter() -> FontFamily {
    FontFamily::new("Inter", fonts::INTER.regular)
        .unwrap()
        .bold(fonts::INTER.bold)
        .unwrap()
}

fn emoji() -> FontFamily {
    FontFamily::new("Emoji", fonts::EMOJI).unwrap()
}

/// Lists each piece of text with whether it is in the emoji font and its number of glyphs.
fn runs(text: &str, style: FontStyle, fonts: &Fonts) -> Vec<(String, bool, usize)> {
    let span = TextSpan {
        text,
        family: None,
        style,
        size: 10.0,
    };
    let shaped = ShapedText::new(&[span], fonts, TextOptions::default()).unwrap();
    assert_eq!(shaped.problems(), []);
    let is_emoji = |font| fonts.face(font).is_some_and(FontFace::has_color_glyphs);
    shaped.lines(10_000.0).unwrap()[0]
        .runs
        .iter()
        .map(|run| {
            let wide = run.glyphs.iter().filter(|glyph| glyph.advance > 0.0);
            let text = shaped.text()[run.range.clone()].to_owned();
            (text, is_emoji(run.font), wide.count())
        })
        .collect()
}

fn regular(text: &str) -> Vec<(String, bool, usize)> {
    runs(
        text,
        FontStyle::REGULAR,
        &Fonts::new().family(inter()).emoji(emoji()),
    )
}

#[test]
fn an_emoji_with_all_its_parts_is_one_glyph() {
    for text in ["😀", "👋🏽", "👨‍👩‍👧‍👦", "🇮🇳", "1️⃣", "❤️", "🏴󠁧󠁢󠁷󠁬󠁳󠁿"]
    {
        assert_eq!(regular(text), [(text.to_owned(), true, 1)]);
    }
}

#[test]
fn other_characters_stay_in_the_text_font() {
    for text in ["123 # *", "© ®", "❤", "❤\u{FE0E}"] {
        assert!(regular(text).iter().all(|(_, is_emoji, _)| !is_emoji));
    }
}

#[test]
fn spaces_after_an_emoji_stay_in_the_text_font() {
    let runs = regular("a 😀 b");
    let texts: Vec<_> = runs.iter().map(|(text, ..)| text.as_str()).collect();
    assert_eq!(texts, ["a ", "😀", " b"]);
}

#[test]
fn emoji_have_no_bold_style_and_need_none() {
    let fonts = Fonts::new().emoji(emoji()).family(inter());
    assert_eq!(
        runs("😀", FontStyle::BOLD, &fonts),
        [("😀".to_owned(), true, 1)]
    );
}

#[test]
fn the_emoji_font_is_never_the_default() {
    let fonts = Fonts::new().emoji(emoji()).family(inter());
    let default = fonts.select(None, FontStyle::REGULAR).unwrap();
    assert!(!fonts.face(default).unwrap().has_color_glyphs());
}

#[test]
fn without_an_emoji_font_emoji_are_reported() {
    let fonts = Fonts::new().family(inter());
    let span = TextSpan {
        text: "😀",
        family: None,
        style: FontStyle::REGULAR,
        size: 10.0,
    };
    let shaped = ShapedText::new(&[span], &fonts, TextOptions::default()).unwrap();
    assert_eq!(
        shaped.problems(),
        [TextProblem::MissingCharacter("😀".to_owned())]
    );
}

#[test]
fn glyphs_without_colors_have_the_color_of_the_text() {
    let face = FontFace::new(fonts::INTER.regular).unwrap();
    let drawing = face.drawing(40);
    let [Shape::Fill(fill)] = drawing.shapes.as_slice() else {
        unreachable!()
    };
    assert_eq!(fill.paint, Paint::Color(Color::Surrounding));
    assert!(!fill.path.is_empty());
}

#[test]
fn every_emoji_can_be_drawn() {
    let face = FontFace::new(fonts::EMOJI).unwrap();
    let drawn = (0..4000)
        .map(|glyph| face.drawing(glyph * 10))
        .filter(|drawing| !drawing.shapes.is_empty())
        .count();
    assert!(drawn > 400, "{drawn}");
}
