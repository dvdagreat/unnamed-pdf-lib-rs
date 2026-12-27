//! Loads fonts and turns text into positioned glyphs.

mod color_glyph;
mod error;
mod face;
mod family;
mod fonts;
mod itemize;
mod line;
mod outline;
mod paragraph;
mod shape;
mod unicode;

pub use error::{FontError, TextError, TextProblem};
pub use face::{Decoration, FontFace, FontMetrics};
pub use family::{FontFamily, FontStyle};
pub use fonts::{FontId, Fonts};
pub use line::{Line, LineRun, ShapedText, TextOptions, TextSize, TextSpan};
pub use shape::Glyph;
pub use unicode::is_right_to_left;
