use unnamed_pdf::{Color, Document, PageSize, RenderError, Section, render};

fn two_pages() -> Document {
    Document::new()
        .section(Section::new(PageSize::A4).background(Color::rgb(255, 0, 0)))
        .section(Section::new(PageSize::A5))
}

#[test]
fn the_output_is_a_pdf() {
    let bytes = render(&two_pages()).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.7"));
    assert!(bytes.trim_ascii_end().ends_with(b"%%EOF"));
}

#[test]
fn rendering_twice_gives_the_same_bytes() {
    assert_eq!(render(&two_pages()), render(&two_pages()));
}

#[test]
fn layout_errors_reach_the_caller() {
    assert_eq!(render(&Document::new()), Err(RenderError::NoSections));
}
