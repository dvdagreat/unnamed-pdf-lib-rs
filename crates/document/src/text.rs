use crate::box_style::box_style_methods;
use crate::text_style::text_style_methods;
use crate::{BoxStyle, Link, TextStyle};

/// A piece of text with its own style.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Span {
    pub content: SpanContent,
    pub style: TextStyle,
    pub link: Option<Box<Link>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanContent {
    Text(String),
    /// The number of the current page. Works in headers, footers and watermarks.
    PageNumber,
    /// The number of pages in the document.
    PageCount,
    /// The number of the page on which the component with this id starts.
    PageOf(String),
}

impl Default for SpanContent {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl Span {
    pub fn new(text: impl Into<String>) -> Self {
        SpanContent::Text(text.into()).into()
    }

    /// The number of the current page. Works in headers, footers and watermarks.
    pub fn page_number() -> Self {
        SpanContent::PageNumber.into()
    }

    /// The number of pages in the document.
    pub fn page_count() -> Self {
        SpanContent::PageCount.into()
    }

    /// The number of the page on which the component with this id starts, for a
    /// table of contents or "see page 5". The id can be written as `#id`, as in a link.
    ///
    /// It cannot be clicked unless it also has a link.
    pub fn page_of(id: impl Into<String>) -> Self {
        let mut id = id.into();
        if id.starts_with('#') {
            id.remove(0);
        }
        SpanContent::PageOf(id).into()
    }

    /// Makes the text clickable. The link is a web address or the `#id` of a component.
    ///
    /// It looks like other text unless it has its own style.
    pub fn link(mut self, link: impl Into<Link>) -> Self {
        self.link = Some(Box::new(link.into()));
        self
    }

    text_style_methods!(style);
}

impl From<SpanContent> for Span {
    fn from(content: SpanContent) -> Self {
        Self {
            content,
            ..Self::default()
        }
    }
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
    /// Without a value, the alignment comes from the surrounding component.
    pub align: Option<TextAlign>,
    /// A multiple of the font size. Without it, the font decides.
    pub line_height: Option<f32>,
    pub box_style: BoxStyle,
}

macro_rules! text_block_methods {
    () => {
        /// Adds text that can have its own style.
        pub fn span(mut self, span: impl Into<Span>) -> Self {
            crate::append::append(&mut self.content.spans, span.into());
            self
        }

        pub fn align(mut self, align: TextAlign) -> Self {
            self.content.align = Some(align);
            self
        }

        /// Sets the line height as a multiple of the font size.
        pub fn line_height(mut self, factor: f32) -> Self {
            self.content.line_height = Some(factor);
            self
        }

        text_style_methods!(content.style);
        box_style_methods!(content.box_style);
    };
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Paragraph {
    pub content: TextBlock,
}

impl Paragraph {
    pub fn new(text: impl Into<Span>) -> Self {
        Self::default().span(text)
    }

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
///
/// It stays on the same page as the start of the next component.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Heading {
    pub level: HeadingLevel,
    pub content: TextBlock,
}

impl Default for Heading {
    fn default() -> Self {
        Self {
            level: HeadingLevel::default(),
            content: TextBlock::default(),
        }
        .keep_with_next(true)
    }
}

impl Heading {
    pub fn new(text: impl Into<Span>) -> Self {
        Self::default().span(text)
    }

    text_block_methods!();

    /// Level one is the default.
    pub fn level(mut self, level: HeadingLevel) -> Self {
        self.level = level;
        self
    }
}
