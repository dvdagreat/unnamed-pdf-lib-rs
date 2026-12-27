use document::{Color, Document, Edges, PageSize, Section, mm, pt};

#[test]
fn rotating_a_page_swaps_its_sides() {
    let landscape = PageSize::A4.rotated();
    assert_eq!(landscape.width, PageSize::A4.height);
    assert_eq!(landscape.height, PageSize::A4.width);
    assert_eq!(landscape.rotated(), PageSize::A4);
}

#[test]
fn a_section_keeps_its_page_style() {
    let section = Section::new(PageSize::LETTER)
        .margin(mm(20.0))
        .padding(Edges::symmetric(pt(4.0), pt(8.0)))
        .background(Color::WHITE);

    assert_eq!(section.page.size, PageSize::LETTER);
    assert_eq!(section.page.margin, Edges::all(mm(20.0)));
    assert_eq!(section.page.padding.left, pt(8.0));
    assert_eq!(section.page.background, Some(Color::WHITE));
}

#[test]
fn sections_keep_their_order() {
    let document = Document::new()
        .section(Section::new(PageSize::A4))
        .section(Section::new(PageSize::A5));

    let sizes: Vec<_> = document
        .sections
        .iter()
        .map(|section| section.page.size)
        .collect();
    assert_eq!(sizes, [PageSize::A4, PageSize::A5]);
}
