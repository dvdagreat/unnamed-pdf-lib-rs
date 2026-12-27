use crate::Length;

/// A size or distance that can depend on the surrounding box, as in CSS.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Dimension {
    #[default]
    Auto,
    Length(Length),
    /// 100 is the full size of the surrounding box.
    Percent(f32),
}

impl Dimension {
    pub const ZERO: Self = Self::Length(Length::ZERO);
}

pub const fn percent(value: f32) -> Dimension {
    Dimension::Percent(value)
}

impl From<Length> for Dimension {
    fn from(length: Length) -> Self {
        Self::Length(length)
    }
}
