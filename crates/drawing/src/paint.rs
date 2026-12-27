use crate::{Path, Transform};

#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub path: Path,
    pub is_even_odd: bool,
    pub paint: Paint,
    /// From 0 to 1.
    pub opacity: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Color(Color),
    Gradient(Gradient),
}

impl Paint {
    pub(crate) fn uses_surrounding_color(&self) -> bool {
        match self {
            Self::Color(color) => *color == Color::Surrounding,
            Self::Gradient(gradient) => gradient
                .stops
                .iter()
                .any(|stop| stop.color == Color::Surrounding),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Rgb([u8; 3]),
    /// The color of the text around the drawing. SVG calls it `currentColor`.
    Surrounding,
}

/// Colors that change along a line or between two circles.
///
/// Areas before the first and after the last stop have the color of that stop.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub line: GradientLine,
    /// Ordered by offset. There is at least one.
    pub stops: Vec<Stop>,
    pub transform: Transform,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientLine {
    Linear {
        start: [f32; 2],
        end: [f32; 2],
    },
    Radial {
        start: [f32; 2],
        start_radius: f32,
        end: [f32; 2],
        end_radius: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// From 0 to 1.
    pub offset: f32,
    pub color: Color,
    /// From 0 to 1.
    pub opacity: f32,
}

/// How the colors of a group mix with what is below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}
