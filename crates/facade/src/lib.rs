//! Build PDFs from components.
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use unnamed_pdf::{Document, Fonts, Heading, PageSize, Paragraph, Section, bundled, mm, render};
//!
//! let fonts = Fonts::new().family(bundled::inter()?);
//! let document = Document::new()
//!     .title("Monthly report")
//!     .language("en")
//!     .section(
//!         Section::new(PageSize::A4)
//!             .margin(mm(20.0))
//!             .child(Heading::new("Monthly report"))
//!             .child(Paragraph::new("Sales grew in every region.")),
//!     );
//! let output = render(&document, &fonts)?;
//! assert!(output.bytes.starts_with(b"%PDF-1.7"));
//! assert!(output.warnings.is_empty());
//! # Ok(())
//! # }
//! ```

#[cfg(any(feature = "inter", feature = "noto-sans"))]
pub mod bundled;

use pdf::Accessibility;

pub use document::{
    AccessibilityWarning, Align, Border, BoxStyle, BreakStyle, Color, Component, Container,
    Corners, Dimension, Document, Edges, FlexDirection, FlexItemStyle, FlexStyle, Heading,
    HeadingLevel, Justify, Layer, Length, Metadata, PageSize, PageStyle, Paragraph,
    ParseColorError, Position, Section, Span, SpanContent, TextAlign, TextBlock, TextStyle,
    Watermark, cm, inch, mm, percent, pt, px,
};
pub use layout::LayoutError;
pub use pdf::WriteError;
pub use text::{FontError, FontFamily, FontStyle, Fonts, TextError};

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum RenderError {
    #[error(transparent)]
    Layout(#[from] LayoutError),

    #[error(transparent)]
    Write(#[from] WriteError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub bytes: Vec<u8>,
    /// Details that are missing for accessibility. The PDF is usable but does
    /// not claim PDF/UA-1 while this list has entries.
    pub warnings: Vec<AccessibilityWarning>,
}

/// Turns a document into a PDF file.
pub fn render(document: &Document, fonts: &Fonts) -> Result<Output, RenderError> {
    let pages = layout::layout(document, fonts)?;
    let warnings = document.accessibility_warnings();
    let accessibility = if warnings.is_empty() {
        Accessibility::Complete
    } else {
        Accessibility::Incomplete
    };
    Ok(Output {
        bytes: pdf::write(&pages, fonts, &document.metadata, accessibility)?,
        warnings,
    })
}
