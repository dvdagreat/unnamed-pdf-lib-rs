use unnamed_pdf::{
    AccessibilityWarning, Color, Document, Fonts, LayoutError, PageSize, Section, render,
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
