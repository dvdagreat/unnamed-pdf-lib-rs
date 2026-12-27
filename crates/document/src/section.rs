use crate::{Color, Component, Edges, PageSize, PageStyle};

/// A run of pages that share one page style.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Section {
    pub page: PageStyle,
    pub children: Vec<Component>,
}

impl Section {
    pub const fn new(size: PageSize) -> Self {
        Self {
            page: PageStyle::new(size),
            children: Vec::new(),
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

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        self.children.push(child.into());
        self
    }
}
