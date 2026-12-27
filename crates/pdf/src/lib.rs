//! Writes pages as PDF bytes.

mod bookmarks;
mod color_font;
mod content;
mod drawings;
mod file;
mod font;
mod glyphs;
mod gradients;
mod links;
mod marks;
mod objects;
mod opacity;
mod path;
mod pictures;
mod srgb;
mod stream;
mod tags;
mod xmp;

pub use file::write;

/// Whether the document has every detail that PDF/UA-1 needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessibility {
    Complete,
    Incomplete,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum WriteError {
    #[error("the pages use a font that was not given")]
    UnknownFont,

    #[error("the font `{0}` cannot be embedded")]
    UnsupportedFont(String),
}
