use crate::{Color, Component, Corners, Length};

/// A box that can hold other components.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Container {
    pub style: BoxStyle,
    pub children: Vec<Component>,
}

/// Size and decoration of a box. Width and height include the border.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxStyle {
    pub width: Option<Length>,
    pub height: Option<Length>,
    pub background: Option<Color>,
    pub border: Option<Border>,
    pub radius: Corners,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: Length,
    pub color: Color,
}

impl Container {
    pub fn new() -> Self {
        Self::default()
    }

    /// Without a width, the box fills the space it is in.
    pub const fn width(mut self, width: Length) -> Self {
        self.style.width = Some(width);
        self
    }

    /// Without a height, the box is as tall as its content.
    pub const fn height(mut self, height: Length) -> Self {
        self.style.height = Some(height);
        self
    }

    pub const fn background(mut self, color: Color) -> Self {
        self.style.background = Some(color);
        self
    }

    pub const fn border(mut self, width: Length, color: Color) -> Self {
        self.style.border = Some(Border { width, color });
        self
    }

    pub fn radius(mut self, radius: impl Into<Corners>) -> Self {
        self.style.radius = radius.into();
        self
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        self.children.push(child.into());
        self
    }
}
