use images::Image;

use crate::box_style::box_style_methods;
use crate::{BoxStyle, percent};

/// An image on the page.
///
/// It keeps its proportions. Without a size, one pixel is as large as a CSS
/// pixel, and wide images shrink to the space they are in.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Picture {
    pub style: BoxStyle,
    pub image: Image,
    pub description: Description,
    pub fit: Fit,
}

/// What screen readers say about an image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Description {
    /// Gives an accessibility warning.
    #[default]
    Missing,
    Text(String),
    /// The image adds nothing to the content, so screen readers skip it.
    Decorative,
}

/// How an image fills a box with other proportions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// All of the image is visible, and part of the box can stay empty.
    #[default]
    Contain,
    /// The box is full, and part of the image can be cut off.
    Cover,
    /// The image is stretched.
    Stretch,
}

impl Picture {
    pub fn new(image: Image) -> Self {
        Self {
            style: BoxStyle {
                max_width: percent(100.0),
                ..BoxStyle::default()
            },
            image,
            description: Description::default(),
            fit: Fit::default(),
        }
    }

    /// Describes the image for people who cannot see it.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Description::Text(text.into());
        self
    }

    /// Marks an image that adds nothing to the content, so that screen readers skip it.
    pub fn decorative(mut self) -> Self {
        self.description = Description::Decorative;
        self
    }

    pub const fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    box_style_methods!(style);
}
