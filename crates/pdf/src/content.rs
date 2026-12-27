use document::Color;
use layout::Page;
use pdf_writer::{Content, Name};

/// Decoration is marked as an artifact so that screen readers skip it.
const ARTIFACT: Name = Name(b"Artifact");

/// Writes the drawing instructions of one page.
pub(crate) fn draw_page(page: &Page) -> Vec<u8> {
    let mut content = Content::new();
    if let Some(color) = page.background {
        content.begin_marked_content(ARTIFACT);
        set_fill(&mut content, color);
        content.rect(0.0, 0.0, page.size.width, page.size.height);
        content.fill_nonzero();
        content.end_marked_content();
    }
    content.finish().to_vec()
}

fn set_fill(content: &mut Content, color: Color) {
    let [red, green, blue] =
        [color.red, color.green, color.blue].map(|channel| f32::from(channel) / 255.0);
    content.set_fill_rgb(red, green, blue);
}
