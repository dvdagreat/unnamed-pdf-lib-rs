use crate::TextStyle;
use crate::text_style::text_style_methods;

/// A piece of text with its own style.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Span {
    pub text: String,
    pub style: TextStyle,
}

impl Span {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: TextStyle::default(),
        }
    }

    text_style_methods!(style);
}

impl From<&str> for Span {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Span {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// Left, or right for text that reads from right to left.
    #[default]
    Start,
    /// Right, or left for text that reads from right to left.
    End,
    Left,
    Center,
    Right,
    /// Both sides line up. The last line is aligned to the start.
    Justify,
}

/// Text that flows over lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlock {
    pub spans: Vec<Span>,
    pub style: TextStyle,
    pub align: TextAlign,
    /// A multiple of the font size. Without it, the font decides.
    pub line_height: Option<f32>,
}

macro_rules! text_block_methods {
    () => {
        pub fn new(text: impl Into<Span>) -> Self {
            Self::default().span(text)
        }

        /// Adds text that can have its own style.
        pub fn span(mut self, span: impl Into<Span>) -> Self {
            self.content.spans.push(span.into());
            self
        }

        pub fn align(mut self, align: TextAlign) -> Self {
            self.content.align = align;
            self
        }

        /// Sets the line height as a multiple of the font size.
        pub fn line_height(mut self, factor: f32) -> Self {
            self.content.line_height = Some(factor);
            self
        }

        text_style_methods!(content.style);
    };
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Paragraph {
    pub content: TextBlock,
}

impl Paragraph {
    text_block_methods!();
}

/// The rank of a heading. Screen readers use it to show the outline of a document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeadingLevel {
    #[default]
    One = 1,
    Two,
    Three,
    Four,
    Five,
    Six,
}

/// A title in bold. Its size depends on the level unless it is set.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Heading {
    pub level: HeadingLevel,
    pub content: TextBlock,
}

impl Heading {
    text_block_methods!();

    /// Level one is the default.
    pub fn level(mut self, level: HeadingLevel) -> Self {
        self.level = level;
        self
    }
}
