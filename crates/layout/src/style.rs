//! Translates box styles for the layout engine and rejects values that make no sense.

use document::{
    Align, BoxStyle, Container, Corners, Dimension, Edges, FlexDirection, Justify, Length,
    Position, ReadingDirection,
};
use taffy::{Display, LengthPercentage, LengthPercentageAuto, Style, style_helpers};

use crate::LayoutError;
use crate::geometry::{require_finite, require_valid, require_valid_edges};

pub(crate) fn container_style(
    container: &Container,
    reading: ReadingDirection,
) -> Result<Style, LayoutError> {
    let style = box_style(&container.style, reading)?;
    let Some(direction) = container.direction else {
        return Ok(style);
    };
    let flex = &container.flex;
    require_valid("gap", flex.row_gap)?;
    require_valid("gap", flex.column_gap)?;

    Ok(Style {
        display: Display::Flex,
        flex_direction: match direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: if flex.wraps {
            taffy::FlexWrap::Wrap
        } else {
            taffy::FlexWrap::NoWrap
        },
        justify_content: match flex.justify {
            Justify::Start => taffy::JustifyContent::FLEX_START,
            Justify::Center => taffy::JustifyContent::CENTER,
            Justify::End => taffy::JustifyContent::FLEX_END,
            Justify::SpaceBetween => taffy::JustifyContent::SPACE_BETWEEN,
            Justify::SpaceAround => taffy::JustifyContent::SPACE_AROUND,
            Justify::SpaceEvenly => taffy::JustifyContent::SPACE_EVENLY,
        },
        align_items: align(flex.align),
        gap: taffy::Size {
            width: LengthPercentage::length(flex.column_gap.points()),
            height: LengthPercentage::length(flex.row_gap.points()),
        },
        ..style
    })
}

pub(crate) fn box_style(style: &BoxStyle, reading: ReadingDirection) -> Result<Style, LayoutError> {
    let border = style.border.map_or(Length::ZERO, |border| border.width);
    require_valid("border width", border)?;
    require_valid_radius(style.radius)?;
    require_valid_edges("padding", style.padding)?;
    if !(0.0..=1.0).contains(&style.opacity) {
        return Err(LayoutError::InvalidLength {
            property: "opacity",
            points: style.opacity,
        });
    }
    require_valid("flex grow", document::pt(style.flex.grow))?;
    require_valid("flex shrink", document::pt(style.flex.shrink))?;

    Ok(Style {
        display: Display::Block,
        direction: taffy_direction(reading),
        size: taffy::Size {
            width: size("width", style.width)?,
            height: size("height", style.height)?,
        },
        min_size: taffy::Size {
            width: limit("minimum width", style.min_width)?,
            height: limit("minimum height", style.min_height)?,
        },
        max_size: taffy::Size {
            width: limit("maximum width", style.max_width)?,
            height: limit("maximum height", style.max_height)?,
        },
        margin: distances("margin", style.margin)?,
        padding: taffy::Rect {
            left: LengthPercentage::length(style.padding.left.points()),
            right: LengthPercentage::length(style.padding.right.points()),
            top: LengthPercentage::length(style.padding.top.points()),
            bottom: LengthPercentage::length(style.padding.bottom.points()),
        },
        border: style_helpers::length(border.points()),
        position: match style.position {
            Position::Static => taffy::Position::Static,
            Position::Relative => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
        },
        inset: distances("position", style.inset)?,
        flex_grow: style.flex.grow,
        flex_shrink: style.flex.shrink,
        flex_basis: size("flex basis", style.flex.basis)?,
        align_self: style.flex.align_self.map(align),
        ..Style::default()
    })
}

pub(crate) const fn taffy_direction(reading: ReadingDirection) -> taffy::Direction {
    match reading {
        ReadingDirection::LeftToRight => taffy::Direction::Ltr,
        ReadingDirection::RightToLeft => taffy::Direction::Rtl,
    }
}

fn align(align: Align) -> taffy::AlignItems {
    match align {
        Align::Stretch => taffy::AlignItems::STRETCH,
        Align::Start => taffy::AlignItems::FLEX_START,
        Align::Center => taffy::AlignItems::CENTER,
        Align::End => taffy::AlignItems::FLEX_END,
        Align::Baseline => taffy::AlignItems::BASELINE,
    }
}

fn size(property: &'static str, dimension: Dimension) -> Result<taffy::Dimension, LayoutError> {
    Ok(match dimension {
        Dimension::Auto => taffy::Dimension::auto(),
        Dimension::Length(length) => {
            require_valid(property, length)?;
            taffy::Dimension::length(length.points())
        }
        Dimension::Percent(percent) => {
            require_valid(property, document::pt(percent))?;
            taffy::Dimension::percent(percent / 100.0)
        }
    })
}

fn limit(
    property: &'static str,
    dimension: Dimension,
) -> Result<LengthPercentageAuto, LayoutError> {
    if let Dimension::Length(value) = dimension {
        require_valid(property, value)?;
    }
    distance(property, dimension)
}

/// Distances may be negative, unlike sizes.
fn distance(
    property: &'static str,
    dimension: Dimension,
) -> Result<LengthPercentageAuto, LayoutError> {
    Ok(match dimension {
        Dimension::Auto => LengthPercentageAuto::auto(),
        Dimension::Length(length) => {
            require_finite(property, length.points())?;
            LengthPercentageAuto::length(length.points())
        }
        Dimension::Percent(percent) => {
            require_finite(property, percent)?;
            LengthPercentageAuto::percent(percent / 100.0)
        }
    })
}

fn distances(
    property: &'static str,
    edges: Edges<Dimension>,
) -> Result<taffy::Rect<LengthPercentageAuto>, LayoutError> {
    Ok(taffy::Rect {
        left: distance(property, edges.left)?,
        right: distance(property, edges.right)?,
        top: distance(property, edges.top)?,
        bottom: distance(property, edges.bottom)?,
    })
}

fn require_valid_radius(radius: Corners) -> Result<(), LayoutError> {
    [
        radius.top_left,
        radius.top_right,
        radius.bottom_right,
        radius.bottom_left,
    ]
    .into_iter()
    .try_for_each(|length| require_valid("corner radius", length))
}
