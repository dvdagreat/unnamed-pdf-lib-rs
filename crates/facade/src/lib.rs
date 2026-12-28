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

#[cfg(any(feature = "inter", feature = "noto-sans", feature = "emoji"))]
pub mod bundled;

use pdf::Accessibility;

pub use document::{
    AccessibilityWarning, Align, Bookmarks, Border, BoxStyle, BreakStyle, Cell, Color, Column,
    ColumnWidth, Component, Container, Corners, DataProblem, DataUse, Description, Dimension,
    Divider, Document, Edges, Fit, FlexDirection, FlexItemStyle, FlexStyle, Heading, HeadingLevel,
    ImageSource, Justify, Layer, Length, LinePattern, Link, List, ListItem, ListMarker, Metadata,
    PageSize, PageStyle, Paragraph, ParseColorError, Picture, Position, ReadingDirection, Row,
    Section, Span, SpanContent, Table, TableLines, TextAlign, TextBlock, TextStyle, VerticalAlign,
    Watermark, cm, inch, mm, percent, pt, px,
};
pub use images::{ErrorCorrection, Image, ImageError};
#[cfg(feature = "json")]
pub use json;
pub use layout::{ContentProblem, LayoutError, ProblemKind};
pub use pdf::WriteError;
pub use text::{FontError, FontFamily, FontStyle, Fonts, TextError};

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum RenderError {
    #[error(transparent)]
    Layout(#[from] LayoutError),

    #[error(transparent)]
    Write(#[from] WriteError),

    /// Only [`render_strict`] returns this.
    #[error("the content does not fit the design: {}", join(.0))]
    Content(Vec<ContentProblem>),
}

fn join(problems: &[ContentProblem]) -> String {
    let texts: Vec<String> = problems.iter().map(ToString::to_string).collect();
    texts.join("; ")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub bytes: Vec<u8>,
    /// Details that are missing for accessibility. The PDF is usable but does
    /// not claim PDF/UA-1 while this list has entries.
    pub warnings: Vec<AccessibilityWarning>,
    /// Content that does not fit or cannot be shown as the document asks.
    pub problems: Vec<ContentProblem>,
}

/// Turns a document into a PDF file.
///
/// Content that does not fit still gives a PDF. It grows past its box, and
/// [`Output::problems`] says where. Use this with data that is not known in
/// advance.
pub fn render(document: &Document, fonts: &Fonts) -> Result<Output, RenderError> {
    let layout = layout::layout(document, fonts)?;
    let warnings = document.accessibility_warnings();
    let accessibility = if warnings.is_empty() {
        Accessibility::Complete
    } else {
        Accessibility::Incomplete
    };
    Ok(Output {
        bytes: pdf::write(
            layout.pages,
            &layout.tags,
            fonts,
            &document.metadata,
            accessibility,
        )?,
        warnings,
        problems: layout.problems,
    })
}

/// Turns a document into a PDF file, or returns an error if any content does not fit.
///
/// Use this to check a design while it is being made.
pub fn render_strict(document: &Document, fonts: &Fonts) -> Result<Output, RenderError> {
    let output = render(document, fonts)?;
    if output.problems.is_empty() {
        Ok(output)
    } else {
        Err(RenderError::Content(output.problems))
    }
}
