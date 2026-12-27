use std::fmt;

use harfrust::font::Blob;

use crate::{FontError, FontFace};

/// Which of the four fonts in a family to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontStyle {
    pub bold: bool,
    pub italic: bool,
}

impl FontStyle {
    pub const REGULAR: Self = Self::new(false, false);
    pub const BOLD: Self = Self::new(true, false);
    pub const ITALIC: Self = Self::new(false, true);
    pub const BOLD_ITALIC: Self = Self::new(true, true);
    pub const ALL: [Self; 4] = [Self::REGULAR, Self::BOLD, Self::ITALIC, Self::BOLD_ITALIC];

    pub const fn new(bold: bool, italic: bool) -> Self {
        Self { bold, italic }
    }
}

impl fmt::Display for FontStyle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match (self.bold, self.italic) {
            (false, false) => "regular",
            (true, false) => "bold",
            (false, true) => "italic",
            (true, true) => "bold italic",
        })
    }
}

/// A named group of fonts. Bold and italic can be used only when their files are added.
#[derive(Clone, Debug)]
#[must_use]
pub struct FontFamily {
    name: String,
    regular: FontFace,
    bold: Option<FontFace>,
    italic: Option<FontFace>,
    bold_italic: Option<FontFace>,
}

impl FontFamily {
    pub fn new(name: impl Into<String>, regular: impl Into<Blob>) -> Result<Self, FontError> {
        Ok(Self {
            name: name.into(),
            regular: FontFace::new(regular)?,
            bold: None,
            italic: None,
            bold_italic: None,
        })
    }

    pub fn bold(mut self, font: impl Into<Blob>) -> Result<Self, FontError> {
        self.bold = Some(FontFace::new(font)?);
        Ok(self)
    }

    pub fn italic(mut self, font: impl Into<Blob>) -> Result<Self, FontError> {
        self.italic = Some(FontFace::new(font)?);
        Ok(self)
    }

    pub fn bold_italic(mut self, font: impl Into<Blob>) -> Result<Self, FontError> {
        self.bold_italic = Some(FontFace::new(font)?);
        Ok(self)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn face(&self, style: FontStyle) -> Option<&FontFace> {
        match (style.bold, style.italic) {
            (false, false) => Some(&self.regular),
            (true, false) => self.bold.as_ref(),
            (false, true) => self.italic.as_ref(),
            (true, true) => self.bold_italic.as_ref(),
        }
    }

    /// The styles that text in this family can use.
    pub fn styles(&self) -> impl Iterator<Item = FontStyle> {
        FontStyle::ALL
            .into_iter()
            .filter(|&style| self.face(style).is_some())
    }
}
