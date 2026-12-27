use crate::{Color, Edges, Length, inch, mm};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: Length,
    pub height: Length,
}

impl PageSize {
    pub const A3: Self = Self::new(mm(297.0), mm(420.0));
    pub const A4: Self = Self::new(mm(210.0), mm(297.0));
    pub const A5: Self = Self::new(mm(148.0), mm(210.0));
    pub const A6: Self = Self::new(mm(105.0), mm(148.0));
    pub const LETTER: Self = Self::new(inch(8.5), inch(11.0));
    pub const LEGAL: Self = Self::new(inch(8.5), inch(14.0));

    pub const fn new(width: Length, height: Length) -> Self {
        Self { width, height }
    }

    /// Swaps width and height.
    #[must_use]
    pub const fn rotated(self) -> Self {
        Self::new(self.height, self.width)
    }
}

/// The page box, from the outside in: background, margin, padding, content.
///
/// The background covers the whole page. Headers and footers go in the margin.
/// Padding is the space between the margin and the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageStyle {
    pub size: PageSize,
    pub margin: Edges,
    pub padding: Edges,
    pub background: Option<Color>,
}

impl PageStyle {
    pub const fn new(size: PageSize) -> Self {
        Self {
            size,
            margin: Edges::ZERO,
            padding: Edges::ZERO,
            background: None,
        }
    }
}
