use crate::Length;

/// One radius for each corner of a rectangle, in CSS order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    pub top_left: Length,
    pub top_right: Length,
    pub bottom_right: Length,
    pub bottom_left: Length,
}

impl Corners {
    pub const fn new(
        top_left: Length,
        top_right: Length,
        bottom_right: Length,
        bottom_left: Length,
    ) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    pub const fn all(radius: Length) -> Self {
        Self::new(radius, radius, radius, radius)
    }
}

impl From<Length> for Corners {
    fn from(radius: Length) -> Self {
        Self::all(radius)
    }
}
