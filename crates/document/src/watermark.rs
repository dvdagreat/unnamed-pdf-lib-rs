use crate::Component;

/// Components that appear on every page, below everything but the page background.
///
/// They are centered on the page. Absolute components are placed relative to
/// the page instead.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Watermark {
    pub children: Vec<Component>,
    /// Clockwise, as in CSS. The center of the page stays in place.
    pub degrees: f32,
}

impl Watermark {
    pub fn new(child: impl Into<Component>) -> Self {
        Self {
            children: vec![child.into()],
            degrees: 0.0,
        }
    }

    /// Turns the watermark clockwise. Use -45 for text that rises to the right.
    pub const fn rotate(mut self, degrees: f32) -> Self {
        self.degrees = degrees;
        self
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        self.children.push(child.into());
        self
    }
}
