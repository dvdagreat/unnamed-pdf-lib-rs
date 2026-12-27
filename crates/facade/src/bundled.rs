//! Font families that are compiled into the program.
//!
//! Each needs the feature with the same name.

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

fn load(files: FamilyFiles) -> Result<FontFamily, FontError> {
    FontFamily::new(files.name, files.regular)?
        .bold(files.bold)?
        .italic(files.italic)?
        .bold_italic(files.bold_italic)
}
