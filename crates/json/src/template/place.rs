//! Where a design can take values from data.

/// A part of the format. Everything that is not listed here is fixed, such as
/// sizes and colors, so that data can never make a design invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Place {
    Document,
    Section,
    Layer,
    Watermark,
    Component,
    /// The rows of a table.
    Rows,
    Row,
    Cell,
    /// An item of a list.
    Item,
    /// Text or a piece of it.
    Span,
    Text,
    /// Text that means the same when it is blank and when it is left out.
    OptionalText,
    /// The `#id` of a component.
    Reference,
    Fixed,
}

impl Place {
    /// The place of a field.
    pub(crate) fn field(self, name: &str) -> Self {
        match (self, name) {
            (Self::Document, "title" | "author" | "subject" | "keywords")
            | (Self::Component | Self::Item | Self::Cell, "id" | "link")
            | (Self::Component, "description")
            | (Self::Span, "link") => Self::OptionalText,
            (Self::Span, "pageOf") => Self::Reference,
            (Self::Document, "watermark") => Self::Watermark,
            (Self::Document, "sections") => Self::Section,
            (Self::Section, "header" | "footer" | "children")
            | (
                Self::Layer | Self::Watermark | Self::Component | Self::Item | Self::Cell,
                "children",
            ) => Self::Component,
            (Self::Section, "layers") => Self::Layer,
            (Self::Component, "text") => Self::Span,
            (Self::Component, "name") | (Self::Span, "text") => Self::Text,
            (Self::Component, "items") => Self::Item,
            (Self::Component, "header" | "rows") => Self::Rows,
            (Self::Row, "cells") => Self::Cell,
            _ => Self::Fixed,
        }
    }

    /// The place of what a list holds.
    pub(crate) const fn element(self) -> Self {
        match self {
            Self::Rows => Self::Row,
            Self::Row => Self::Cell,
            other => other,
        }
    }

    pub(crate) const fn can_have_values(self) -> bool {
        matches!(
            self,
            Self::Cell
                | Self::Item
                | Self::Span
                | Self::Text
                | Self::OptionalText
                | Self::Reference
        )
    }

    /// Whether objects can be hidden. A cell cannot, because the cells after it
    /// would move to other columns.
    pub(crate) const fn can_be_hidden(self) -> bool {
        matches!(
            self,
            Self::Section
                | Self::Layer
                | Self::Watermark
                | Self::Component
                | Self::Row
                | Self::Item
                | Self::Span
        )
    }
}
