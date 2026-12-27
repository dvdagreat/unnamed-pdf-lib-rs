use layout::Page;
use pdf_writer::{Pdf, Rect, Ref};

use crate::content::draw_page;

const CATALOG: Ref = Ref::new(1);
const PAGE_TREE: Ref = Ref::new(2);
const FIRST_FREE: Ref = Ref::new(3);

/// Writes pages as a PDF 1.7 file.
pub fn write(pages: &[Page]) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let mut next = FIRST_FREE;

    let page_ids: Vec<Ref> = pages
        .iter()
        .map(|page| write_page(&mut pdf, &mut next, page))
        .collect();

    pdf.catalog(CATALOG).pages(PAGE_TREE);
    pdf.pages(PAGE_TREE)
        .count(i32::try_from(page_ids.len()).unwrap_or(i32::MAX))
        .kids(page_ids);
    pdf.finish()
}

fn write_page(pdf: &mut Pdf, next: &mut Ref, page: &Page) -> Ref {
    let page_id = next.bump();
    let content_id = next.bump();

    pdf.stream(content_id, &draw_page(page));

    let mut dictionary = pdf.page(page_id);
    dictionary
        .parent(PAGE_TREE)
        .media_box(Rect::new(0.0, 0.0, page.size.width, page.size.height))
        .contents(content_id);
    dictionary.resources();
    page_id
}
