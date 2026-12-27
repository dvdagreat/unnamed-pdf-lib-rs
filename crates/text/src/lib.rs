//! Loads fonts and turns text into positioned glyphs.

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
pub use outline::OutlineStep;
pub use shape::Glyph;
