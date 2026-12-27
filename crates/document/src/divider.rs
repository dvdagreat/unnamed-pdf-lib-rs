use crate::box_style::box_style_methods;
use crate::{BoxStyle, Color, Length, pt};

/// A line that separates content.
///
/// A horizontal divider is as wide as the box around it. A vertical one is
/// meant for rows and is as tall as the row. Screen readers skip dividers.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Divider {
    pub style: BoxStyle,
    pub is_vertical: bool,
    pub thickness: Length,
    pub color: Color,
    pub pattern: LinePattern,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinePattern {
    #[default]
    Solid,
    Dashed,
    /// Round dots.
    Dotted,
}

impl Default for Divider {
    fn default() -> Self {
        Self {
            style: BoxStyle::default(),
            is_vertical: false,
            thickness: pt(1.0),
            color: Color::rgb(209, 213, 219),
            pattern: LinePattern::default(),
        }
    }
}

impl Divider {
    /// A thin gray line from left to right.
    pub fn new() -> Self {
        Self::default()
    }

    /// A thin gray line from top to bottom.
    pub fn vertical() -> Self {
        Self {
            is_vertical: true,
            ..Self::default()
        }
    }

    pub const fn thickness(mut self, thickness: Length) -> Self {
        self.thickness = thickness;
        self
    }

    pub const fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub const fn pattern(mut self, pattern: LinePattern) -> Self {
        self.pattern = pattern;
        self
    }

    box_style_methods!(style);
}
