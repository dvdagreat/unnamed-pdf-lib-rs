use drawing::{Path, Step};
use layout::{Radii, Rect};
use pdf_writer::Content;

/// Distance of a curve's control points that makes it closest to a quarter circle.
const ARC_CONTROL: f32 = 0.552_284_8;

/// Adds the outline of a rectangle to the current path.
///
/// PDF measures y from the bottom of the page, so `rect` is flipped using `page_height`.
pub(crate) fn add_rect(content: &mut Content, rect: Rect, radii: Radii, page_height: f32) {
    let (left, right) = (rect.x, rect.x + rect.width);
    let top = page_height - rect.y;
    let bottom = top - rect.height;

    if radii.is_square() {
        content.rect(left, bottom, rect.width, rect.height);
        return;
    }

    let outset = |radius: f32| radius * (1.0 - ARC_CONTROL);
    let Radii {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    } = radii;

    content.move_to(left + top_left, top);
    content.line_to(right - top_right, top);
    content.cubic_to(
        right - outset(top_right),
        top,
        right,
        top - outset(top_right),
        right,
        top - top_right,
    );
    content.line_to(right, bottom + bottom_right);
    content.cubic_to(
        right,
        bottom + outset(bottom_right),
        right - outset(bottom_right),
        bottom,
        right - bottom_right,
        bottom,
    );
    content.line_to(left + bottom_left, bottom);
    content.cubic_to(
        left + outset(bottom_left),
        bottom,
        left,
        bottom + outset(bottom_left),
        left,
        bottom + bottom_left,
    );
    content.line_to(left, top - top_left);
    content.cubic_to(
        left,
        top - outset(top_left),
        left + outset(top_left),
        top,
        left + top_left,
        top,
    );
    content.close_path();
}

pub(crate) fn add_path(content: &mut Content, path: &Path) {
    for step in path.steps() {
        match *step {
            Step::MoveTo([x, y]) => content.move_to(x, y),
            Step::LineTo([x, y]) => content.line_to(x, y),
            Step::CurveTo([[x1, y1], [x2, y2], [x, y]]) => content.cubic_to(x1, y1, x2, y2, x, y),
            Step::Close => content.close_path(),
        };
    }
}
