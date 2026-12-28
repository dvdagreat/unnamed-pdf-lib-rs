use unnamed_pdf::{
    AccessibilityWarning, Color, Container, Document, Fonts, Image, LayoutError, PageSize, Picture,
    ReadingDirection, Section, pt, render, render_strict,
};

const PDF_UA_CLAIM: &[u8] = b"<pdfuaid:part>1</pdfuaid:part>";
const PDF_A_CLAIM: &[u8] = b"<pdfaid:part>2</pdfaid:part>";

fn two_pages() -> Document {
    Document::new()
        .title("Two pages")
        .language("en")
        .section(Section::new(PageSize::A4).background(Color::rgb(255, 0, 0)))
        .section(Section::new(PageSize::A5))
}

fn contains(bytes: &[u8], text: &[u8]) -> bool {
    bytes.windows(text.len()).any(|window| window == text)
}

#[test]
fn the_output_is_a_pdf() {
    let output = render(&two_pages(), &Fonts::new()).unwrap();
    assert!(output.bytes.starts_with(b"%PDF-1.7"));
    assert!(output.bytes.trim_ascii_end().ends_with(b"%%EOF"));
}

#[test]
fn rendering_twice_gives_the_same_bytes() {
    assert_eq!(
        render(&two_pages(), &Fonts::new()),
        render(&two_pages(), &Fonts::new())
    );
}

#[test]
fn layout_errors_reach_the_caller() {
    assert_eq!(
        render(&Document::new(), &Fonts::new()),
        Err(LayoutError::NoSections.into())
    );
}

#[test]
fn a_complete_document_claims_both_standards() {
    let output = render(&two_pages(), &Fonts::new()).unwrap();
    assert_eq!(output.warnings, []);
    assert!(contains(&output.bytes, PDF_A_CLAIM));
    assert!(contains(&output.bytes, PDF_UA_CLAIM));
}

#[test]
fn missing_details_give_warnings_and_drop_the_accessibility_claim() {
    let document = Document::new().section(Section::new(PageSize::A4));
    let output = render(&document, &Fonts::new()).unwrap();

    assert_eq!(
        output.warnings,
        [
            AccessibilityWarning::MissingTitle,
            AccessibilityWarning::MissingLanguage
        ]
    );
    assert!(contains(&output.bytes, PDF_A_CLAIM));
    assert!(!contains(&output.bytes, PDF_UA_CLAIM));
}

fn overfull() -> Document {
    Document::new().title("Badge").language("en").section(
        Section::new(PageSize::A6).child(
            Container::new()
                .height(pt(10.0))
                .id("badge")
                .child(Container::new().height(pt(15.0))),
        ),
    )
}

#[test]
fn rendering_works_when_content_does_not_fit() {
    let output = render(&overfull(), &Fonts::new()).unwrap();
    assert_eq!(output.problems.len(), 1);
    assert_eq!(output.problems[0].element.as_deref(), Some("badge"));
    assert!(contains(&output.bytes, PDF_UA_CLAIM));
}

#[test]
fn strict_rendering_turns_problems_into_an_error() {
    let error = render_strict(&overfull(), &Fonts::new()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the content does not fit the design: `badge`: the content is 5.0 pt taller than its box"
    );
    assert!(render_strict(&two_pages(), &Fonts::new()).is_ok());
}

#[test]
fn an_image_without_a_description_gives_a_warning() {
    let bytes = include_bytes!("../../../tests/images/rgb.jpg");
    let logo = Picture::new(Image::new(bytes).unwrap()).id("logo");
    let with = |picture: Picture| {
        let document = Document::new()
            .title("Logo")
            .language("en")
            .section(Section::new(PageSize::A6).child(picture));
        render(&document, &Fonts::new()).unwrap()
    };

    let output = with(logo.clone());
    assert_eq!(
        output.warnings,
        [AccessibilityWarning::MissingDescription {
            id: Some("logo".to_owned())
        }]
    );
    assert_eq!(
        output.warnings[0].to_string(),
        "the image `logo` has no description"
    );
    assert_eq!(with(logo.clone().description("Example logo")).warnings, []);
    assert_eq!(with(logo.decorative()).warnings, []);
}

#[test]
fn an_image_is_stored_once() {
    let bytes = include_bytes!("../../../tests/images/rgb.jpg");
    let with = |count| {
        let section = (0..count).fold(Section::new(PageSize::A4), |section, _| {
            section.child(Picture::new(Image::new(bytes).unwrap()).decorative())
        });
        let document = Document::new()
            .title("Logos")
            .language("en")
            .section(section);
        render(&document, &Fonts::new()).unwrap().bytes.len()
    };
    assert!(with(20) < with(1) + bytes.len());
}

#[test]
fn viewers_know_the_reading_direction() {
    let direction = |document: &Document| {
        let bytes = render(document, &Fonts::new()).unwrap().bytes;
        let file = lopdf::Document::load_mem(&bytes).unwrap();
        let preferences = file.catalog().unwrap().get(b"ViewerPreferences").unwrap();
        let direction = preferences.as_dict().unwrap().get(b"Direction");
        direction
            .map(|name| name.as_name().unwrap().to_owned())
            .ok()
    };
    let document = two_pages();
    assert_eq!(direction(&document), None);
    let reversed = document.reading_direction(ReadingDirection::RightToLeft);
    assert_eq!(direction(&reversed), Some(b"R2L".to_vec()));
}
