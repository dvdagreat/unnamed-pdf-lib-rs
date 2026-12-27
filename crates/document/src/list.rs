use crate::append::append;
use crate::box_style::box_style_methods;
use crate::{BoxStyle, Component, Container, Length, Paragraph, Span, TextStyle};

/// Items below each other with a bullet or a number in front.
///
/// Items can hold any components, including other lists.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct List {
    pub style: BoxStyle,
    pub items: Vec<ListItem>,
    pub marker: ListMarker,
    /// The number of the first item.
    pub start: u32,
    /// The space between items.
    pub gap: Length,
    /// The space in front of the items, which holds the markers. Without a
    /// value, it is as wide as the widest marker needs.
    pub indent: Option<Length>,
    pub text_style: TextStyle,
    /// What it does not set is taken from the text of the list.
    pub marker_style: TextStyle,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct ListItem {
    pub content: Container,
    /// Shown instead of the marker of the list.
    pub marker: Option<ListMarker>,
}

/// What is in front of a list item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ListMarker {
    /// A disc, or a circle and then a square in lists inside of other lists.
    #[default]
    Bullet,
    Disc,
    Circle,
    Square,
    /// 1. 2. 3.
    Number,
    /// a. b. c.
    LowerLetter,
    /// A. B. C.
    UpperLetter,
    /// i. ii. iii.
    LowerRoman,
    /// I. II. III.
    UpperRoman,
    /// The same text for each item.
    Text(String),
    None,
}

impl Default for List {
    fn default() -> Self {
        Self {
            style: BoxStyle::default(),
            items: Vec::new(),
            marker: ListMarker::default(),
            start: 1,
            gap: Length::ZERO,
            indent: None,
            text_style: TextStyle::default(),
            marker_style: TextStyle::default(),
        }
    }
}

impl List {
    /// A list with bullets.
    pub fn new(items: impl IntoIterator<Item = impl Into<ListItem>>) -> Self {
        Self {
            items: items.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// A list with the numbers 1, 2, 3 and so on.
    pub fn numbered(items: impl IntoIterator<Item = impl Into<ListItem>>) -> Self {
        Self::new(items).marker(ListMarker::Number)
    }

    pub fn item(mut self, item: impl Into<ListItem>) -> Self {
        self.items.push(item.into());
        self
    }

    pub fn marker(mut self, marker: ListMarker) -> Self {
        self.marker = marker;
        self
    }

    /// Sets the number of the first item.
    pub const fn start(mut self, number: u32) -> Self {
        self.start = number;
        self
    }

    /// Sets the space between items.
    pub const fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    /// Sets the space in front of the items, which holds the markers.
    pub const fn indent(mut self, indent: Length) -> Self {
        self.indent = Some(indent);
        self
    }

    /// Sets the style of text inside that does not set its own.
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }

    pub fn marker_style(mut self, style: TextStyle) -> Self {
        self.marker_style = style;
        self
    }

    box_style_methods!(style);
}

impl ListItem {
    pub fn new(content: impl Into<Component>) -> Self {
        Self::default().child(content)
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        append(&mut self.content.children, child.into());
        self
    }

    /// Replaces the marker that the list gives to the item.
    pub fn marker(mut self, marker: ListMarker) -> Self {
        self.marker = Some(marker);
        self
    }

    box_style_methods!(content.style);
}

impl<C: Into<Component>> From<C> for ListItem {
    fn from(content: C) -> Self {
        Self::new(content)
    }
}

impl From<&str> for ListItem {
    fn from(text: &str) -> Self {
        Self::new(Paragraph::new(text))
    }
}

impl From<String> for ListItem {
    fn from(text: String) -> Self {
        Self::new(Paragraph::new(text))
    }
}

impl From<Span> for ListItem {
    fn from(span: Span) -> Self {
        Self::new(Paragraph::new(span))
    }
}
