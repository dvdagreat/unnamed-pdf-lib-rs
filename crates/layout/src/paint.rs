use document::Color;

use crate::Rect;

/// One drawing instruction. Later items cover earlier ones.
#[derive(Clone, Debug, PartialEq)]
pub enum PaintItem {
    Box(PaintedBox),
}

/// The visible parts of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedBox {
    pub rect: Rect,
    pub radii: Radii,
    pub background: Option<Color>,
    pub border: Option<PaintedBorder>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedBorder {
    pub width: f32,
    pub color: Color,
}

/// Corner radii in points that fit the box they belong to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Radii {
    pub fn is_square(self) -> bool {
        self == Self::default()
    }

    /// Shrinks all radii by the same factor when two on one side would overlap, as CSS does.
    #[must_use]
    pub fn fitted_to(self, rect: Rect) -> Self {
        let sides = [
            (rect.width, self.top_left + self.top_right),
            (rect.width, self.bottom_left + self.bottom_right),
            (rect.height, self.top_left + self.bottom_left),
            (rect.height, self.top_right + self.bottom_right),
        ];
        let factor = sides
            .into_iter()
            .filter(|(_, used)| *used > 0.0)
            .map(|(available, used)| available / used)
            .fold(1.0, f32::min);
        self.map(|radius| radius * factor)
    }

    /// The radii of the edge on the inner side of a border.
    #[must_use]
    pub fn inside_border(self, width: f32) -> Self {
        self.map(|radius| (radius - width).max(0.0))
    }

    fn map(self, change: impl Fn(f32) -> f32) -> Self {
        Self {
            top_left: change(self.top_left),
            top_right: change(self.top_right),
            bottom_right: change(self.bottom_right),
            bottom_left: change(self.bottom_left),
        }
    }
}
