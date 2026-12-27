//! Font families that are compiled into the program.
//!
//! Each needs the feature with the same name.

#[cfg(any(feature = "inter", feature = "noto-sans"))]
use fonts::FamilyFiles;

use crate::{FontError, FontFamily};

#[cfg(feature = "inter")]
pub fn inter() -> Result<FontFamily, FontError> {
    load(fonts::INTER)
}

#[cfg(feature = "noto-sans")]
pub fn noto_sans() -> Result<FontFamily, FontError> {
    load(fonts::NOTO_SANS)
}

/// Color emoji, to be added with [`Fonts::emoji`](crate::Fonts::emoji).
#[cfg(feature = "emoji")]
pub fn emoji() -> Result<FontFamily, FontError> {
    FontFamily::new("Noto Color Emoji", fonts::EMOJI)
}

#[cfg(any(feature = "inter", feature = "noto-sans"))]
fn load(files: FamilyFiles) -> Result<FontFamily, FontError> {
    FontFamily::new(files.name, files.regular)?
        .bold(files.bold)?
        .italic(files.italic)?
        .bold_italic(files.bold_italic)
}
