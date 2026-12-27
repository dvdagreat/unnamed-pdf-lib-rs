//! Writes pages as PDF bytes.

mod content;
mod file;
mod opacity;
mod path;
mod srgb;
mod xmp;

pub use file::write;

/// Whether the document has every detail that PDF/UA-1 needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessibility {
    Complete,
    Incomplete,
}
