use crate::{Color, Component, Edges, Layer, PageSize, PageStyle};

/// A run of pages that share one page style.
///
/// Every section starts on a new page and has as many pages as its content needs.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Section {
    pub page: PageStyle,
    pub header: Option<Component>,
    pub footer: Option<Component>,
    pub children: Vec<Component>,
    pub layers: Vec<Layer>,
}

impl Section {
    pub const fn new(size: PageSize) -> Self {
        Self {
            page: PageStyle::new(size),
            header: None,
            footer: None,
            children: Vec::new(),
            layers: Vec::new(),
        }
    }

    pub fn margin(mut self, margin: impl Into<Edges>) -> Self {
        self.page.margin = margin.into();
        self
    }

    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.page.padding = padding.into();
        self
    }

    pub const fn background(mut self, color: Color) -> Self {
        self.page.background = Some(color);
        self
    }

    /// Repeats a component in the top margin of every page.
    ///
    /// The margin grows if the component is taller.
    pub fn header(mut self, header: impl Into<Component>) -> Self {
        self.header = Some(header.into());
        self
    }

    /// Repeats a component in the bottom margin of every page.
    ///
    /// The margin grows if the component is taller.
    pub fn footer(mut self, footer: impl Into<Component>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        self.children.push(child.into());
        self
    }

    pub fn layer(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }
}
