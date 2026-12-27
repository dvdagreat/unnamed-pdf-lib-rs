//! Loads fonts and turns text into positioned glyphs.

mod error;
mod face;
mod family;
mod fonts;

pub use error::{FontError, TextError};
pub use face::{Decoration, FontFace, FontMetrics};
pub use family::{FontFamily, FontStyle};
pub use fonts::{FontId, Fonts};
