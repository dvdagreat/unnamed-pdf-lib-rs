use std::collections::BTreeMap;

use images::Image;

use crate::{DataProblem, Metadata, ReadingDirection, Section, TextStyle, Watermark};

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Document {
    pub metadata: Metadata,
    /// The text style that components start from.
    pub text_style: TextStyle,
    pub watermark: Option<Watermark>,
    pub sections: Vec<Section>,
    pub bookmarks: Bookmarks,
    /// Images that pictures refer to by name.
    pub images: BTreeMap<String, Image>,
    /// What a template did not find in its data. It becomes part of the
    /// problems that rendering reports.
    pub data_problems: Vec<DataProblem>,
}

/// The outline that viewers show beside the pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bookmarks {
    /// Each heading is an entry, except in headers and footers.
    #[default]
    FromHeadings,
    None,
}

impl Document {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.metadata.title = Some(title.into());
        self
    }

    /// Sets the main language as a tag such as `en`, `hi` or `pt-BR`.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.metadata.language = Some(language.into());
        self
    }

    /// Sets the side on which lines, rows and tables start. `left` and `right` stay as they are.
    pub const fn reading_direction(mut self, direction: ReadingDirection) -> Self {
        self.metadata.reading_direction = direction;
        self
    }

    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.metadata.author = Some(author.into());
        self
    }

    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.metadata.subject = Some(subject.into());
        self
    }

    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.metadata.keywords.push(keyword.into());
        self
    }

    /// Sets the style of all text that does not set its own.
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }

    /// Shows components in the background of every page.
    pub fn watermark(mut self, watermark: Watermark) -> Self {
        self.watermark = Some(watermark);
        self
    }

    /// Gives an image a name that pictures can refer to. It replaces an image with the same name.
    pub fn image(mut self, name: impl Into<String>, image: Image) -> Self {
        self.images.insert(name.into(), image);
        self
    }

    /// Decides whether viewers show the headings as an outline beside the pages.
    pub const fn bookmarks(mut self, bookmarks: Bookmarks) -> Self {
        self.bookmarks = bookmarks;
        self
    }

    pub fn section(mut self, section: Section) -> Self {
        self.sections.push(section);
        self
    }
}
