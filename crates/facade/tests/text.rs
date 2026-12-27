#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use lopdf::{Dictionary, Document as PdfFile, Object};
use unnamed_pdf::{
    AccessibilityWarning, Color, Document, FontFamily, FontStyle, Fonts, Heading, HeadingLevel,
    LayoutError, PageSize, Paragraph, RenderError, Section, Span, TextError, Watermark, bundled,
    render,
};

fn document(section: Section) -> Document {
    Document::new()
        .title("Test")
        .language("en")
        .section(section)
}

fn a4() -> Section {
    Section::new(PageSize::A4)
}

fn inter() -> Fonts {
    Fonts::new().family(bundled::inter().unwrap())
}

fn font_file(name: &str) -> Vec<u8> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts/");
    std::fs::read(format!("{folder}{name}")).unwrap()
}

fn open(section: Section, fonts: &Fonts) -> PdfFile {
    let output = render(&document(section), fonts).unwrap();
    PdfFile::load_mem(&output.bytes).unwrap()
}

fn dictionaries<'a>(file: &'a PdfFile, kind: &[u8]) -> Vec<&'a Dictionary> {
    file.objects
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(dictionary) => Some(dictionary),
            Object::Stream(stream) => Some(&stream.dict),
            _ => None,
        })
        .filter(|dictionary| dictionary.has_type(kind))
        .collect()
}

fn page_instructions(file: &PdfFile) -> String {
    let page = file.page_iter().next().unwrap();
    String::from_utf8_lossy(&file.get_page_content(page)).into_owned()
}

#[test]
fn text_is_tagged_with_its_meaning_in_reading_order() {
    let file = open(
        a4().child(Heading::new("Title"))
            .child(Paragraph::new("Body"))
            .child(Heading::new("Part").level(HeadingLevel::Two)),
        &inter(),
    );
    let tags: BTreeMap<i64, String> = dictionaries(&file, b"StructElem")
        .into_iter()
        .filter_map(|tag| {
            let part = tag.get(b"K").ok()?.as_array().ok()?.first()?;
            let marker = part.as_dict().ok()?.get(b"MCID").ok()?.as_i64().ok()?;
            let role = tag.get(b"S").ok()?.as_name().ok()?;
            Some((marker, String::from_utf8_lossy(role).into_owned()))
        })
        .collect();
    assert_eq!(tags.into_values().collect::<Vec<_>>(), ["H1", "P", "H2"]);

    let content = page_instructions(&file);
    for start in [
        "/H1 <</MCID 0>> BDC",
        "/P <</MCID 1>> BDC",
        "/H2 <</MCID 2>> BDC",
    ] {
        let compact = content.replace(['\n', ' '], "");
        assert!(
            compact.contains(&start.replace(' ', "")),
            "{start} is missing"
        );
    }
}

#[test]
fn only_used_fonts_are_embedded_and_only_in_part() {
    let fonts = inter().family(bundled::noto_sans().unwrap());
    let output = render(&document(a4().child(Paragraph::new("Hi"))), &fonts).unwrap();
    let file = PdfFile::load_mem(&output.bytes).unwrap();

    assert_eq!(dictionaries(&file, b"FontDescriptor").len(), 1);
    assert!(output.bytes.len() < 10_000, "{} bytes", output.bytes.len());
}

#[test]
fn each_style_uses_its_own_font() {
    let paragraph = Paragraph::new("regular ")
        .span(Span::new("bold ").bold(true))
        .span(Span::new("italic ").italic(true))
        .span(Span::new("both").bold(true).italic(true));
    let file = open(a4().child(paragraph), &inter());
    let mut names: Vec<String> = dictionaries(&file, b"FontDescriptor")
        .into_iter()
        .map(|font| {
            let name = font.get(b"FontName").unwrap().as_name().unwrap();
            String::from_utf8_lossy(name)
                .split_once('+')
                .unwrap()
                .1
                .to_owned()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Inter-Bold",
            "Inter-BoldItalic",
            "Inter-Italic",
            "Inter-Regular"
        ]
    );
}

#[test]
fn bold_without_a_bold_font_is_an_error() {
    let regular = FontFamily::new("Inter", font_file("Inter-CFF-Subset.otf")).unwrap();
    let fonts = Fonts::new().family(regular);
    let missing_bold = Err(RenderError::Layout(LayoutError::Text(
        TextError::MissingStyle {
            family: "Inter".to_owned(),
            style: FontStyle::BOLD,
        },
    )));

    let paragraph = document(a4().child(Paragraph::new("Bold").bold(true)));
    assert_eq!(render(&paragraph, &fonts), missing_bold);
    let heading = document(a4().child(Heading::new("Title")));
    assert_eq!(render(&heading, &fonts), missing_bold);
    let plain_heading = document(a4().child(Heading::new("Title").bold(false)));
    assert!(render(&plain_heading, &fonts).is_ok());
}

#[test]
fn text_without_fonts_is_an_error() {
    let result = render(&document(a4().child(Paragraph::new("Hi"))), &Fonts::new());
    assert_eq!(
        result,
        Err(RenderError::Layout(LayoutError::Text(TextError::NoFonts)))
    );
}

#[test]
fn fonts_with_cff_outlines_are_embedded() {
    let fonts =
        Fonts::new().family(FontFamily::new("Inter", font_file("Inter-CFF-Subset.otf")).unwrap());
    let file = open(a4().child(Paragraph::new("Office file")), &fonts);
    let descriptor = dictionaries(&file, b"FontDescriptor")[0];
    assert!(descriptor.has(b"FontFile3"));
}

#[test]
fn marks_are_drawn_as_shapes_and_do_not_count_as_text() {
    let fonts = Fonts::new().family(
        FontFamily::new("Devanagari", font_file("NotoSansDevanagari-Regular.ttf")).unwrap(),
    );
    let file = open(a4().child(Paragraph::new("कृ")), &fonts);
    let page = file.page_iter().next().unwrap();

    assert_eq!(file.extract_text(&[1]).unwrap().trim(), "कृ");
    assert!(page_instructions(&file).contains("Do"));
    assert!(
        file.get_page_resources(page)
            .unwrap()
            .0
            .unwrap()
            .has(b"XObject")
    );
}

#[test]
fn underlines_are_decoration_in_the_color_of_the_text() {
    let red = Color::rgb(255, 0, 0);
    let content = page_instructions(&open(
        a4().child(Paragraph::new("Link").underline(true).color(red)),
        &inter(),
    ));
    let (text, decoration) = content.split_once("/Artifact BMC").unwrap();
    assert!(text.contains("1 0 0 rg"));
    assert!(decoration.contains(" re"));
}

#[test]
fn skipped_heading_levels_give_a_warning() {
    let section = a4()
        .child(Heading::new("One"))
        .child(Heading::new("Three").level(HeadingLevel::Three))
        .child(Heading::new("Two").level(HeadingLevel::Two));
    let output = render(&document(section), &inter()).unwrap();

    assert_eq!(output.warnings.len(), 1);
    assert_eq!(
        output.warnings[0],
        AccessibilityWarning::SkippedHeadingLevel {
            previous: Some(HeadingLevel::One),
            level: HeadingLevel::Three
        }
    );
    assert_eq!(
        output.warnings[0].to_string(),
        "a level 3 heading follows a level 1 heading, so a level is skipped"
    );
}

#[test]
fn a_text_that_continues_on_the_next_page_has_one_tag() {
    let lines = vec!["line"; 80].join("\n");
    let file = open(a4().child(Paragraph::new(lines)), &inter());
    let tags = dictionaries(&file, b"StructElem");
    let paragraph = tags
        .iter()
        .find(|tag| tag.get(b"S").unwrap().as_name().unwrap() == b"P")
        .unwrap();
    let parts = paragraph.get(b"K").unwrap().as_array().unwrap();
    let page_of = |part: &Object| part.as_dict().unwrap().get(b"Pg").unwrap().clone();

    assert_eq!(tags.len(), 2);
    assert_eq!(parts.len(), 2);
    assert_ne!(page_of(&parts[0]), page_of(&parts[1]));
}

#[test]
fn repeated_text_is_not_tagged() {
    let section = a4()
        .header(Paragraph::new("Header"))
        .footer(Paragraph::new("Page ").span(Span::page_number()));
    let document =
        document(section).watermark(Watermark::new(Paragraph::new("DRAFT")).rotate(30.0));
    let output = render(&document, &inter()).unwrap();
    let file = PdfFile::load_mem(&output.bytes).unwrap();

    assert_eq!(dictionaries(&file, b"StructElem").len(), 1);
    let compact = page_instructions(&file).replace(['\n', ' '], "");
    assert_eq!(
        compact.matches("/Artifact<</Type/Pagination>>BDC").count(),
        3
    );
}
