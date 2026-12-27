use document::{Edges, Length};

use crate::LayoutError;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// A rectangle in points. The origin is the top left corner of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn covering(size: Size) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        }
    }

    pub(crate) const fn right(self) -> f32 {
        self.x + self.width
    }

    pub(crate) const fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// Whether `next` continues this rectangle to the right.
    pub(crate) fn is_beside(self, next: Self) -> bool {
        const TOLERANCE: f32 = 0.01;
        let differences = [
            self.right() - next.x,
            self.y - next.y,
            self.height - next.height,
        ];
        differences
            .iter()
            .all(|difference| difference.abs() < TOLERANCE)
    }

    /// The part that is left inside the edges. Width and height can become negative.
    #[must_use]
    pub fn inset(self, edges: Edges) -> Self {
        Self {
            x: self.x + edges.left.points(),
            y: self.y + edges.top.points(),
            width: self.width - (edges.left + edges.right).points(),
            height: self.height - (edges.top + edges.bottom).points(),
        }
    }
}

pub(crate) fn require_finite(property: &'static str, points: f32) -> Result<(), LayoutError> {
    if points.is_finite() {
        Ok(())
    } else {
        Err(LayoutError::InvalidLength { property, points })
    }
}

pub(crate) fn require_valid(property: &'static str, length: Length) -> Result<(), LayoutError> {
    let points = length.points();
    if points.is_finite() && points >= 0.0 {
        Ok(())
    } else {
        Err(LayoutError::InvalidLength { property, points })
    }
}

pub(crate) fn require_valid_edges(property: &'static str, edges: Edges) -> Result<(), LayoutError> {
    [edges.top, edges.right, edges.bottom, edges.left]
        .into_iter()
        .try_for_each(|length| require_valid(property, length))
}
