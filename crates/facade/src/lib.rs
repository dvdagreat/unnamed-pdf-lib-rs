//! Build PDFs from components.
//!
//! ```
//! use unnamed_pdf::{Color, Document, PageSize, Section, mm, render};
//!
//! let document = Document::new()
//!     .title("Monthly report")
//!     .language("en")
//!     .section(
//!         Section::new(PageSize::A4)
//!             .margin(mm(20.0))
//!             .background(Color::rgb(250, 248, 240)),
//!     );
//! let output = render(&document)?;
//! assert!(output.bytes.starts_with(b"%PDF-1.7"));
//! assert!(output.warnings.is_empty());
//! # Ok::<(), unnamed_pdf::RenderError>(())
//! ```

use pdf::Accessibility;

pub use document::{
    AccessibilityWarning, Border, BoxStyle, Color, Component, Container, Corners, Document, Edges,
    Length, Metadata, PageSize, PageStyle, ParseColorError, Section, cm, inch, mm, pt, px,
};
pub use layout::LayoutError as RenderError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub bytes: Vec<u8>,
    /// Details that are missing for accessibility. The PDF is usable but does
    /// not claim PDF/UA-1 while this list has entries.
    pub warnings: Vec<AccessibilityWarning>,
}

/// Turns a document into a PDF file.
pub fn render(document: &Document) -> Result<Output, RenderError> {
    let pages = layout::layout(document)?;
    let warnings = document.accessibility_warnings();
    let accessibility = if warnings.is_empty() {
        Accessibility::Complete
    } else {
        Accessibility::Incomplete
    };
    Ok(Output {
        bytes: pdf::write(&pages, &document.metadata, accessibility),
        warnings,
    })
}
