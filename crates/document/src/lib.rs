//! Components, styles and units that describe a document.

mod accessibility;
mod color;
mod document;
mod edges;
mod length;
mod metadata;
mod page;
mod section;

pub use accessibility::AccessibilityWarning;
pub use color::{Color, ParseColorError};
pub use document::Document;
pub use edges::Edges;
pub use length::{Length, cm, inch, mm, pt, px};
pub use metadata::Metadata;
pub use page::{PageSize, PageStyle};
pub use section::Section;
