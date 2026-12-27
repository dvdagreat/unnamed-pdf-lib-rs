use crate::{Dimension, Length};

/// One value for each side of a rectangle, in CSS order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges<T = Length> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl Edges {
    pub const ZERO: Self = Self::all(Length::ZERO);
}

impl<T: Copy> Edges<T> {
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub const fn all(value: T) -> Self {
        Self::new(value, value, value, value)
    }

    pub const fn symmetric(vertical: T, horizontal: T) -> Self {
        Self::new(vertical, horizontal, vertical, horizontal)
    }
}

impl From<Length> for Edges {
    fn from(length: Length) -> Self {
        Self::all(length)
    }
}

impl From<Length> for Edges<Dimension> {
    fn from(length: Length) -> Self {
        Self::all(length.into())
    }
}

impl From<Dimension> for Edges<Dimension> {
    fn from(dimension: Dimension) -> Self {
        Self::all(dimension)
    }
}

impl From<Edges> for Edges<Dimension> {
    fn from(edges: Edges) -> Self {
        Self::new(
            edges.top.into(),
            edges.right.into(),
            edges.bottom.into(),
            edges.left.into(),
        )
    }
}
