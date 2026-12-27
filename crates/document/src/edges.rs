use crate::Length;

/// One length for each side of a rectangle, in CSS order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub top: Length,
    pub right: Length,
    pub bottom: Length,
    pub left: Length,
}

impl Edges {
    pub const ZERO: Self = Self::all(Length::ZERO);

    pub const fn new(top: Length, right: Length, bottom: Length, left: Length) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub const fn all(length: Length) -> Self {
        Self::new(length, length, length, length)
    }

    pub const fn symmetric(vertical: Length, horizontal: Length) -> Self {
        Self::new(vertical, horizontal, vertical, horizontal)
    }
}

impl From<Length> for Edges {
    fn from(length: Length) -> Self {
        Self::all(length)
    }
}
