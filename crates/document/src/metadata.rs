/// Facts about the document that viewers and screen readers use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Vec<String>,
    /// A language tag such as `en`, `hi` or `pt-BR`.
    pub language: Option<String>,
    pub reading_direction: ReadingDirection,
}

/// The side on which lines, rows and tables start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadingDirection {
    /// Text in scripts such as Arabic still starts on the right.
    #[default]
    LeftToRight,
    /// Everything starts on the right, including rows, the columns of tables and
    /// text that begins with a number or a Latin word.
    RightToLeft,
}
