//! Components, styles and units that describe a document.

mod color;
mod edges;
mod length;

pub use color::{Color, ParseColorError};
pub use edges::Edges;
pub use length::{Length, cm, inch, mm, pt, px};
