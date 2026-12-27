use crate::box_style::box_style_methods;
use crate::{BoxStyle, Component, Length, TextAlign, TextStyle};

/// A box that can hold other components.
///
/// Children are placed below each other, or in a row or column that works like
/// a CSS flex container.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Container {
    pub style: BoxStyle,
    /// Without a direction, children are placed below each other.
    pub direction: Option<FlexDirection>,
    /// Has an effect only when there is a direction.
    pub flex: FlexStyle,
    /// The style of text inside that does not set its own.
    pub text_style: TextStyle,
    /// The alignment of text inside that does not set its own.
    pub text_align: Option<TextAlign>,
    pub children: Vec<Component>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

/// How a row or column places its children.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlexStyle {
    pub justify: Justify,
    pub align: Align,
    pub wraps: bool,
    pub row_gap: Length,
    pub column_gap: Length,
}

/// Placement along the direction of a row or column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// Equal space between children.
    SpaceBetween,
    /// Equal space around each child.
    SpaceAround,
    /// Equal space between children and at both ends.
    SpaceEvenly,
}

/// Placement across the direction of a row or column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Children become as tall as the row or as wide as the column.
    #[default]
    Stretch,
    Start,
    Center,
    End,
    /// The first lines of text line up.
    Baseline,
}

impl Container {
    /// Places children below each other.
    pub fn new() -> Self {
        Self::default()
    }

    /// Places children next to each other.
    pub fn row() -> Self {
        Self::new().direction(FlexDirection::Row)
    }

    /// Places children below each other and lets them share the free height.
    pub fn column() -> Self {
        Self::new().direction(FlexDirection::Column)
    }

    pub const fn direction(mut self, direction: FlexDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Places children along a row or column.
    pub const fn justify(mut self, justify: Justify) -> Self {
        self.flex.justify = justify;
        self
    }

    /// Places children across a row or column.
    pub const fn align(mut self, align: Align) -> Self {
        self.flex.align = align;
        self
    }

    /// Lets a row or column continue on a new line when it is full.
    pub const fn wrap(mut self, enabled: bool) -> Self {
        self.flex.wraps = enabled;
        self
    }

    /// The space between children in a row or column.
    pub const fn gap(mut self, gap: Length) -> Self {
        self.flex.row_gap = gap;
        self.flex.column_gap = gap;
        self
    }

    /// Sets the style of text inside that does not set its own.
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }

    /// Sets the alignment of text inside that does not set its own.
    pub const fn text_align(mut self, align: TextAlign) -> Self {
        self.text_align = Some(align);
        self
    }

    pub fn child(mut self, child: impl Into<Component>) -> Self {
        crate::append::append(&mut self.children, child.into());
        self
    }

    box_style_methods!(style);
}
