//! Shapes, colors and gradients that make up a vector drawing.

mod paint;
mod path;
mod transform;

pub use paint::{Blend, Color, Fill, Gradient, GradientLine, Paint, Stop};
pub use path::{Path, Step};
pub use transform::Transform;

/// A drawing in its own coordinates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// Nothing outside of this area is visible.
    pub bounds: Bounds,
    /// Later shapes cover earlier ones.
    pub shapes: Vec<Shape>,
}

impl Drawing {
    /// Whether any part takes the color of the text around the drawing.
    pub fn uses_surrounding_color(&self) -> bool {
        self.shapes.iter().any(Shape::uses_surrounding_color)
    }
}

impl Shape {
    fn uses_surrounding_color(&self) -> bool {
        match self {
            Self::Fill(fill) => fill.paint.uses_surrounding_color(),
            Self::Group(group) => {
                let mask = group.mask.iter().flat_map(|mask| &mask.shapes);
                group
                    .shapes
                    .iter()
                    .chain(mask)
                    .any(Self::uses_surrounding_color)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Fill(Fill),
    Group(Group),
}

/// Shapes that are combined first and then drawn as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub shapes: Vec<Shape>,
    /// From 0 to 1.
    pub opacity: f32,
    pub blend: Blend,
    pub clip: Option<Clip>,
    pub mask: Option<Mask>,
}

/// Hides everything outside of a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub path: Path,
    pub is_even_odd: bool,
}

/// Shapes that decide how visible each point of a group is.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub kind: MaskKind,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskKind {
    /// Opaque parts of the mask are visible.
    Alpha,
    /// Bright parts of the mask are visible.
    Luminance,
}

impl Default for Group {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Group {
    pub const fn new(shapes: Vec<Shape>) -> Self {
        Self {
            shapes,
            opacity: 1.0,
            blend: Blend::Normal,
            clip: None,
            mask: None,
        }
    }

    /// Whether the shapes have to be combined before they are drawn.
    pub fn is_isolated(&self) -> bool {
        self.opacity < 1.0 || self.blend != Blend::Normal || self.mask.is_some()
    }
}

impl Bounds {
    pub fn width(self) -> f32 {
        self.max_x - self.min_x
    }

    pub fn height(self) -> f32 {
        self.max_y - self.min_y
    }
}
