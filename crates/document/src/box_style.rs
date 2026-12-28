use crate::{Align, Color, Corners, Dimension, Edges, Length, Link};

/// The box around a component. All values work as in CSS.
///
/// Width and height include padding and border.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStyle {
    /// Names the component in the problems that rendering reports.
    pub id: Option<String>,
    pub width: Dimension,
    pub height: Dimension,
    pub min_width: Dimension,
    pub min_height: Dimension,
    pub max_width: Dimension,
    pub max_height: Dimension,
    pub margin: Edges<Dimension>,
    pub padding: Edges,
    pub border: Option<Border>,
    pub radius: Corners,
    pub background: Option<Color>,
    /// From 0, which is invisible, to 1. The component fades as a whole, with
    /// everything inside it.
    pub opacity: f32,
    pub position: Position,
    /// Distance from each side, for components that are not static.
    pub inset: Edges<Dimension>,
    pub flex: FlexItemStyle,
    pub breaks: BreakStyle,
    /// Makes the whole component clickable.
    pub link: Option<Box<Link>>,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            id: None,
            width: Dimension::Auto,
            height: Dimension::Auto,
            min_width: Dimension::Auto,
            min_height: Dimension::Auto,
            max_width: Dimension::Auto,
            max_height: Dimension::Auto,
            margin: Edges::all(Dimension::ZERO),
            padding: Edges::ZERO,
            border: None,
            radius: Corners::default(),
            background: None,
            opacity: 1.0,
            position: Position::Static,
            inset: Edges::all(Dimension::Auto),
            flex: FlexItemStyle::default(),
            breaks: BreakStyle::default(),
            link: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: Length,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Static,
    /// Moved from its normal place without affecting other components.
    /// Absolute components inside it are placed relative to it.
    Relative,
    /// Taken out of the normal flow and placed relative to the nearest
    /// surrounding component that is not static, or else to the page content.
    Absolute,
}

/// How a component behaves inside a row or column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlexItemStyle {
    pub grow: f32,
    pub shrink: f32,
    pub basis: Dimension,
    pub align_self: Option<Align>,
}

impl Default for FlexItemStyle {
    fn default() -> Self {
        Self {
            grow: 0.0,
            shrink: 1.0,
            basis: Dimension::Auto,
            align_self: None,
        }
    }
}

/// How a component behaves where a page ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BreakStyle {
    /// Starts on a new page.
    pub before: bool,
    /// Moves to the next page as a whole if it does not fit.
    pub keep_together: bool,
    /// Stays on the same page as the start of the next component.
    pub keep_with_next: bool,
}

/// Adds the methods that set box styles. `$style` is the path to the [`BoxStyle`].
macro_rules! box_style_methods {
    ($($style:ident).+) => {
        /// Names the component in the problems that rendering reports.
        pub fn id(mut self, id: impl Into<String>) -> Self {
            self.$($style).+.id = Some(id.into());
            self
        }

        /// Without a width, the component fills the space it is in.
        pub fn width(mut self, width: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.width = width.into();
            self
        }

        /// Without a height, the component is as tall as its content.
        pub fn height(mut self, height: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.height = height.into();
            self
        }

        pub fn min_width(mut self, width: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.min_width = width.into();
            self
        }

        pub fn min_height(mut self, height: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.min_height = height.into();
            self
        }

        pub fn max_width(mut self, width: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.max_width = width.into();
            self
        }

        pub fn max_height(mut self, height: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.max_height = height.into();
            self
        }

        /// The space around the component. Automatic margins on both sides center it.
        pub fn margin(mut self, margin: impl Into<$crate::Edges<$crate::Dimension>>) -> Self {
            self.$($style).+.margin = margin.into();
            self
        }

        /// The space between the border and the content.
        pub fn padding(mut self, padding: impl Into<$crate::Edges>) -> Self {
            self.$($style).+.padding = padding.into();
            self
        }

        pub fn border(mut self, width: $crate::Length, color: $crate::Color) -> Self {
            self.$($style).+.border = Some($crate::Border { width, color });
            self
        }

        pub fn radius(mut self, radius: impl Into<$crate::Corners>) -> Self {
            self.$($style).+.radius = radius.into();
            self
        }

        /// From 0, which is invisible, to 1.
        pub fn opacity(mut self, opacity: f32) -> Self {
            self.$($style).+.opacity = opacity;
            self
        }

        pub fn background(mut self, color: $crate::Color) -> Self {
            self.$($style).+.background = Some(color);
            self
        }

        pub fn position(mut self, position: $crate::Position) -> Self {
            self.$($style).+.position = position;
            self
        }

        /// Distance from the top. Has no effect on static components.
        pub fn top(mut self, distance: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.inset.top = distance.into();
            self
        }

        /// Distance from the right. Has no effect on static components.
        pub fn right(mut self, distance: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.inset.right = distance.into();
            self
        }

        /// Distance from the bottom. Has no effect on static components.
        pub fn bottom(mut self, distance: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.inset.bottom = distance.into();
            self
        }

        /// Distance from the left. Has no effect on static components.
        pub fn left(mut self, distance: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.inset.left = distance.into();
            self
        }

        /// The share of free space that the component takes in a row or column.
        pub fn grow(mut self, factor: f32) -> Self {
            self.$($style).+.flex.grow = factor;
            self
        }

        /// How much the component gives way when a row or column is too small.
        pub fn shrink(mut self, factor: f32) -> Self {
            self.$($style).+.flex.shrink = factor;
            self
        }

        /// The size in a row or column before it grows or shrinks.
        pub fn basis(mut self, basis: impl Into<$crate::Dimension>) -> Self {
            self.$($style).+.flex.basis = basis.into();
            self
        }

        /// Overrides the alignment that the row or column sets.
        pub fn align_self(mut self, align: $crate::Align) -> Self {
            self.$($style).+.flex.align_self = Some(align);
            self
        }

        /// Makes the whole component clickable. The link is a web address or the `#id`
        /// of another component.
        pub fn link(mut self, link: impl Into<$crate::Link>) -> Self {
            self.$($style).+.link = Some(Box::new(link.into()));
            self
        }

        /// Starts the component on a new page.
        pub fn break_before(mut self, enabled: bool) -> Self {
            self.$($style).+.breaks.before = enabled;
            self
        }

        /// Moves the component to the next page as a whole if it does not fit.
        pub fn keep_together(mut self, enabled: bool) -> Self {
            self.$($style).+.breaks.keep_together = enabled;
            self
        }

        /// Keeps the component on the same page as the start of the next one.
        pub fn keep_with_next(mut self, enabled: bool) -> Self {
            self.$($style).+.breaks.keep_with_next = enabled;
            self
        }
    };
}
pub(crate) use box_style_methods;
