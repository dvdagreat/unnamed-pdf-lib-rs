//! Build PDFs from components.
//!
//! ```
//! use unnamed_pdf::{Color, Document, PageSize, Section, mm, render};
//!
//! let document = Document::new().section(
//!     Section::new(PageSize::A4)
//!         .margin(mm(20.0))
//!         .background(Color::rgb(250, 248, 240)),
//! );
//! let bytes = render(&document)?;
//! assert!(bytes.starts_with(b"%PDF-1.7"));
//! # Ok::<(), unnamed_pdf::RenderError>(())
//! ```

pub use document::{
    Color, Document, Edges, Length, PageSize, PageStyle, ParseColorError, Section, cm, inch, mm,
    pt, px,
};
pub use layout::LayoutError as RenderError;

/// Turns a document into the bytes of a PDF file.
pub fn render(document: &Document) -> Result<Vec<u8>, RenderError> {
    let pages = layout::layout(document)?;
    Ok(pdf::write(&pages))
}
