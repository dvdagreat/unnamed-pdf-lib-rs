use images::{ErrorCorrection, Image};

use crate::box_style::box_style_methods;
use crate::{BoxStyle, Color, Length, percent};

/// An image on the page, such as a photo, a logo or an icon.
///
/// It keeps its proportions. Without a size, one pixel is as large as a CSS
/// pixel, and wide images shrink to the space they are in.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Picture {
    pub style: BoxStyle,
    pub image: ImageSource,
    pub description: Description,
    pub fit: Fit,
    /// For the parts of an SVG image that use `currentColor`. Without it, they
    /// have the color of the surrounding text.
    pub color: Option<Color>,
}

/// Where the content of a picture comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum ImageSource {
    Loaded(Image),
    /// The name of an image that is added with [`Document::image`](crate::Document::image).
    /// So one design can show other images each time.
    Named(String),
    QrCode {
        text: String,
        correction: ErrorCorrection,
    },
}

impl From<Image> for ImageSource {
    fn from(image: Image) -> Self {
        Self::Loaded(image)
    }
}

impl From<&str> for ImageSource {
    fn from(name: &str) -> Self {
        Self::Named(name.to_owned())
    }
}

impl From<String> for ImageSource {
    fn from(name: String) -> Self {
        Self::Named(name)
    }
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
    /// Shows an image, or the one that the document has under a name.
    pub fn new(image: impl Into<ImageSource>) -> Self {
        Self {
            style: BoxStyle {
                max_width: percent(100.0),
                ..BoxStyle::default()
            },
            image: image.into(),
            description: Description::default(),
            fit: Fit::default(),
            color: None,
        }
    }

    /// A decorative image in a square with sides of `size`.
    pub fn icon(image: impl Into<ImageSource>, size: Length) -> Self {
        Self::new(image).width(size).height(size).decorative()
    }

    /// A QR code that phones can read, usually a web address.
    ///
    /// It is black unless it has a [`color`](Self::color), and it needs a light
    /// background. Long texts need a larger code.
    pub fn qr_code(text: impl Into<String>) -> Self {
        let text = text.into();
        let description = format!("QR code: {text}");
        Self::new(ImageSource::QrCode {
            text,
            correction: ErrorCorrection::default(),
        })
        .description(description)
    }

    /// Sets how much of a QR code can be dirty or covered. Other images stay as they are.
    pub fn correction(mut self, level: ErrorCorrection) -> Self {
        if let ImageSource::QrCode { correction, .. } = &mut self.image {
            *correction = level;
        }
        self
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

    /// Sets the color of the parts of an SVG image that use `currentColor`.
    pub const fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    box_style_methods!(style);
}
