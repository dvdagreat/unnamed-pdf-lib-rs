//! Components, styles and units that describe a document.

mod color;
mod document;
mod edges;
mod length;
mod page;
mod section;

pub use color::{Color, ParseColorError};
pub use document::Document;
pub use edges::Edges;
pub use length::{Length, cm, inch, mm, pt, px};
pub use page::{PageSize, PageStyle};
pub use section::Section;
