use std::ops::Range;
use std::sync::Arc;

use document::{Color, Corners, HeadingLevel, Link};
use images::Image;
use text::{FontId, Glyph};

use crate::{Rect, TagId};

/// One drawing instruction. Later items cover earlier ones.
#[derive(Clone, Debug, PartialEq)]
pub enum PaintItem {
    Box(PaintedBox),
    Text(PaintedText),
    Image(PaintedImage),
    Dashes(PaintedDashes),
    Rotated(RotatedItems),
    Faded(FadedItems),
    Link(PaintedLink),
    Bookmark(PaintedBookmark),
    /// The top left corner of a component that links lead to.
    LinkTarget {
        id: String,
        x: f32,
        y: f32,
    },
}

/// Items that are transparent as one picture, so that they do not shine through each other.
#[derive(Clone, Debug, PartialEq)]
pub struct FadedItems {
    /// From 0 to 1.
    pub opacity: f32,
    pub items: Vec<PaintItem>,
}

/// Items that turn together around a point.
#[derive(Clone, Debug, PartialEq)]
pub struct RotatedItems {
    /// Clockwise.
    pub degrees: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub items: Vec<PaintItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaintedText {
    /// The same for all parts of a text that continues on another page. Text
    /// without a tag repeats on several pages, and screen readers skip it.
    pub tag: Option<TagId>,
    /// The complete text, even if only a part is on this page.
    pub text: Arc<str>,
    /// Ordered as in the text.
    pub runs: Vec<PaintedRun>,
    /// Underlines and strikethroughs, drawn over the text.
    pub decorations: Vec<PaintedLine>,
    /// One for each line that a link is on.
    pub links: Vec<PaintedLink>,
}

/// A heading for the outline of the document.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedBookmark {
    pub level: HeadingLevel,
    pub title: String,
    /// Where the heading starts.
    pub y: f32,
}

/// A dashed or dotted line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedDashes {
    pub rect: Rect,
    pub is_vertical: bool,
    /// The length of a dash or the size of a dot.
    pub dash: f32,
    pub gap: f32,
    pub is_round: bool,
    pub color: Color,
}

/// An area that can be clicked.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedLink {
    pub rect: Rect,
    pub target: Link,
    /// What screen readers say about the link.
    pub description: String,
    pub tag: TagId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaintedImage {
    pub image: Image,
    /// The place of the whole image.
    pub rect: Rect,
    /// The area that the image is cut to.
    pub shape: Option<(Rect, Radii)>,
    /// The part on this page, if the image continues on another.
    pub visible: Option<Rect>,
    /// Images without a tag are decoration.
    pub tag: Option<TagId>,
    /// For the parts of a drawing that take the color of the surrounding text.
    pub color: Color,
}

/// Glyphs that share a font, size and color.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedRun {
    pub font: FontId,
    pub size: f32,
    pub color: Color,
    /// The tag of the link that the run belongs to.
    pub link: Option<TagId>,
    pub x: f32,
    pub baseline: f32,
    /// Byte offsets into [`PaintedText::text`].
    pub range: Range<usize>,
    /// Ordered from left to right.
    pub glyphs: Vec<Glyph>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedLine {
    pub rect: Rect,
    pub color: Color,
}

/// The visible parts of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedBox {
    pub rect: Rect,
    /// The part of the box on this page, if it continues on another.
    pub visible: Option<Rect>,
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
    pub(crate) fn of(corners: Corners) -> Self {
        Self {
            top_left: corners.top_left.points(),
            top_right: corners.top_right.points(),
            bottom_right: corners.bottom_right.points(),
            bottom_left: corners.bottom_left.points(),
        }
    }

    pub fn is_square(self) -> bool {
        self == Self::default()
    }

    pub(crate) fn largest(self) -> f32 {
        self.top_left
            .max(self.top_right)
            .max(self.bottom_right)
            .max(self.bottom_left)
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
