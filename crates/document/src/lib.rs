//! Components, styles and units that describe a document.

mod accessibility;
mod color;
mod component;
mod container;
mod corners;
mod document;
mod edges;
mod length;
mod metadata;
mod page;
mod section;
mod text;
mod text_style;

pub use accessibility::AccessibilityWarning;
pub use color::{Color, ParseColorError};
pub use component::Component;
pub use container::{Border, BoxStyle, Container};
pub use corners::Corners;
pub use document::Document;
pub use edges::Edges;
pub use length::{Length, cm, inch, mm, pt, px};
pub use metadata::Metadata;
pub use page::{PageSize, PageStyle};
pub use section::Section;
pub use text::{Heading, HeadingLevel, Paragraph, Span, TextAlign, TextBlock};
pub use text_style::TextStyle;
