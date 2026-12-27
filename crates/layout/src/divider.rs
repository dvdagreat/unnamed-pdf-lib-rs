//! Paints lines that separate content.

use document::{Dimension, Divider, LinePattern};
use taffy::Style;

use crate::geometry::require_valid;
use crate::paint::PaintedDashes;
use crate::{LayoutError, Rect};

/// Lengths of dashes and gaps as multiples of the thickness.
const DASH: f32 = 3.0;
const DASH_GAP: f32 = 3.0;
const DOT_GAP: f32 = 1.0;

/// Makes the box as thick as the line, unless it has its own size.
pub(crate) fn set_thickness(style: &mut Style, divider: &Divider) -> Result<(), LayoutError> {
    require_valid("thickness", divider.thickness)?;
    let thickness = taffy::Dimension::length(divider.thickness.points());
    let own = &divider.style;
    if divider.is_vertical && own.width == Dimension::Auto {
        style.size.width = thickness;
        style.flex_shrink = 0.0;
    } else if !divider.is_vertical && own.height == Dimension::Auto {
        style.size.height = thickness;
        style.flex_shrink = 0.0;
    }
    Ok(())
}

/// The place of the line, which is in the middle of its box.
pub(crate) fn line_in(divider: &Divider, rect: Rect) -> Rect {
    let thickness = divider.thickness.points();
    if divider.is_vertical {
        Rect {
            x: rect.x + (rect.width - thickness) / 2.0,
            width: thickness,
            ..rect
        }
    } else {
        Rect {
            y: rect.y + (rect.height - thickness) / 2.0,
            height: thickness,
            ..rect
        }
    }
}

/// Splits a line into dashes or dots. A solid line has none.
pub(crate) fn dashes(divider: &Divider, line: Rect) -> Option<PaintedDashes> {
    let thickness = divider.thickness.points();
    let (dash, gap, is_round) = match divider.pattern {
        LinePattern::Solid => return None,
        LinePattern::Dashed => (thickness * DASH, thickness * DASH_GAP, false),
        LinePattern::Dotted => (thickness, thickness * DOT_GAP, true),
    };
    let length = if divider.is_vertical {
        line.height
    } else {
        line.width
    };
    let dash = dash.min(length);
    Some(PaintedDashes {
        rect: line,
        is_vertical: divider.is_vertical,
        dash,
        gap: fitted_gap(length, dash, gap),
        is_round,
        color: divider.color,
    })
}

/// Changes the gap so that the line ends with a complete dash.
fn fitted_gap(length: f32, dash: f32, gap: f32) -> f32 {
    let gaps = ((length - dash) / (dash + gap)).round();
    if gaps < 1.0 {
        // Only one dash fits.
        return length;
    }
    let dashes = gaps + 1.0;
    (length - dashes * dash).max(0.0) / gaps
}

#[cfg(test)]
mod tests {
    use super::fitted_gap;

    #[test]
    fn lines_start_and_end_with_a_dash() {
        for length in [10.0, 33.3, 100.0, 512.7] {
            let gap = fitted_gap(length, 3.0, 3.0);
            let dashes = (length + gap) / (3.0 + gap);
            assert!((dashes - dashes.round()).abs() < 0.001, "{length}");
            assert!((1.5..=4.5).contains(&gap), "{length} has a gap of {gap}");
        }
    }

    #[test]
    fn a_short_line_has_one_dash() {
        assert!((fitted_gap(4.0, 3.0, 3.0) - 4.0).abs() < f32::EPSILON);
    }
}
