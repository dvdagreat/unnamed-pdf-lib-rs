use crate::FontStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FontError {
    #[error("the data is not a font in a supported format")]
    UnsupportedFormat,

    #[error("the font is damaged or lacks required tables")]
    Incomplete,
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum TextError {
    #[error("the document has text but no fonts were given")]
    NoFonts,

    #[error("there is no font family named `{0}`")]
    UnknownFamily(String),

    #[error("the font family `{family}` has no {style} font")]
    MissingStyle { family: String, style: FontStyle },

    #[error("no font has a glyph for `{0}`")]
    MissingCharacter(String),

    #[error("the font could not be used for shaping: {0}")]
    Shaping(#[from] harfrust::ShapeError),
}
