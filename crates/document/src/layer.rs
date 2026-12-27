use crate::Component;

/// Components that are stacked above or below the content of a section.
///
/// Each layer starts at the top of the first page of its section and has its
/// own flow, so it does not push the content of other layers.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Layer {
    pub name: String,
    pub order: i32,
    pub children: Vec<Component>,
}

impl Layer {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            order: 1,
            children: Vec::new(),
        }
    }

    /// Higher layers cover lower ones. The content of the section has order 0,
    /// so negative layers lie below it. The default is 1.
    pub const fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        self.children.push(child.into());
        self
    }
}
