#![allow(clippy::unwrap_used)]

use text::{FontError, FontFamily, FontStyle, Fonts, TextError};

fn regular_only() -> FontFamily {
    FontFamily::new("Inter", fonts::INTER.regular).unwrap()
}

#[test]
fn bundled_families_load_in_every_style() {
    for files in [fonts::INTER, fonts::NOTO_SANS] {
        let family = FontFamily::new(files.name, files.regular)
            .and_then(|family| family.bold(files.bold))
            .and_then(|family| family.italic(files.italic))
            .and_then(|family| family.bold_italic(files.bold_italic))
            .unwrap();
        assert_eq!(family.styles().collect::<Vec<_>>(), FontStyle::ALL);
    }
}

#[test]
fn a_family_reports_only_the_styles_it_has() {
    let family = regular_only().bold(fonts::INTER.bold).unwrap();
    assert_eq!(
        family.styles().collect::<Vec<_>>(),
        [FontStyle::REGULAR, FontStyle::BOLD]
    );
}

#[test]
fn a_style_without_a_font_is_an_error() {
    let fonts = Fonts::new().family(regular_only());
    let error = fonts.select(None, FontStyle::BOLD_ITALIC).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the font family `Inter` has no bold italic font"
    );
}

#[test]
fn the_first_family_is_the_default() {
    let noto = FontFamily::new("Noto Sans", fonts::NOTO_SANS.regular).unwrap();
    let fonts = Fonts::new().family(regular_only()).family(noto);
    let default = fonts.select(None, FontStyle::REGULAR).unwrap();
    let named = fonts.select(Some("Noto Sans"), FontStyle::REGULAR).unwrap();

    assert_eq!(
        fonts.face(default).unwrap().postscript_name(),
        "Inter-Regular"
    );
    assert_eq!(
        fonts.face(named).unwrap().postscript_name(),
        "NotoSans-Regular"
    );
}

#[test]
fn unknown_and_missing_families_are_errors() {
    let unknown = Fonts::new()
        .family(regular_only())
        .select(Some("Comic"), FontStyle::REGULAR);
    assert_eq!(unknown, Err(TextError::UnknownFamily("Comic".to_owned())));
    assert_eq!(
        Fonts::new().select(None, FontStyle::REGULAR),
        Err(TextError::NoFonts)
    );
}

#[test]
fn data_that_is_not_a_font_is_rejected() {
    for data in [Vec::new(), b"not a font".to_vec()] {
        assert_eq!(
            FontFamily::new("Broken", data).unwrap_err(),
            FontError::UnsupportedFormat
        );
    }
}

#[test]
fn a_truncated_font_is_rejected() {
    let bytes = fonts::INTER.regular;
    for length in [200, bytes.len() / 2, bytes.len() - 1000] {
        assert_eq!(
            FontFamily::new("Broken", bytes[..length].to_vec()).unwrap_err(),
            FontError::Incomplete,
            "{length} bytes"
        );
    }
}

#[test]
fn metrics_are_relative_to_the_font_size() {
    let family = regular_only();
    let metrics = family.face(FontStyle::REGULAR).unwrap().metrics();
    assert!((0.9..1.0).contains(&metrics.ascent), "{metrics:?}");
    assert!((0.2..0.3).contains(&metrics.descent), "{metrics:?}");
    assert!(metrics.underline.offset < 0.0, "{metrics:?}");
    assert!(metrics.strikethrough.offset > 0.0, "{metrics:?}");
}

#[test]
fn a_font_with_a_name_outside_of_the_file_is_an_error() {
    const FIRST_RECORD: usize = 6;
    const LENGTH: usize = 8;

    let mut bytes = fonts::INTER.regular.to_vec();
    let entry = bytes.windows(4).position(|tag| tag == b"name").unwrap();
    let start = u32::from_be_bytes(bytes[entry + 8..entry + 12].try_into().unwrap());
    let length = usize::try_from(start).unwrap() + FIRST_RECORD + LENGTH;
    bytes[length..length + 4].copy_from_slice(&[0xFF; 4]);
    assert_eq!(
        FontFamily::new("Damaged", bytes).unwrap_err(),
        FontError::Incomplete
    );
}
