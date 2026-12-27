#![cfg(feature = "svg")]
#![allow(clippy::unwrap_used)]

use drawing::{Color, Drawing, MaskKind, Paint, Shape};
use images::{Image, ImageData, ImageError};

fn svg(content: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{content}</svg>"#)
}

fn draw(text: &str) -> Drawing {
    match Image::new(text.as_bytes()).unwrap().data() {
        ImageData::Drawing(drawing) => drawing.clone(),
        ImageData::Pixels(_) => unreachable!(),
    }
}

fn colors(drawing: &Drawing) -> Vec<Color> {
    let color = |shape: &Shape| match shape {
        Shape::Fill(fill) => match &fill.paint {
            Paint::Color(color) => Some(*color),
            Paint::Gradient(_) => None,
        },
        Shape::Group(_) => None,
    };
    drawing.shapes.iter().filter_map(color).collect()
}

#[test]
fn the_size_is_in_css_pixels() {
    let size = |attributes: &str| {
        let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}/>"#);
        let image = Image::new(text.as_bytes()).unwrap();
        (image.width(), image.height())
    };
    assert_eq!(size(r#"width="30" height="20""#), (30.0, 20.0));
    assert_eq!(size(r#"width="1in" height="2in""#), (96.0, 192.0));
    assert_eq!(size(r#"viewBox="0 0 24 12""#), (24.0, 12.0));
}

#[test]
fn a_file_can_start_with_a_mark_spaces_or_a_header() {
    for start in [
        "\u{FEFF}",
        "\n  ",
        "<?xml version=\"1.0\"?>",
        "<!-- icon -->",
    ] {
        assert!(Image::new(format!("{start}{}", svg("")).as_bytes()).is_ok());
    }
}

#[test]
fn current_color_is_the_color_of_the_surrounding_text() {
    let shapes = r#"<path fill="currentColor" d="M0 0h5v5z"/><path fill="red" d="M0 0h5v5z"/>"#;
    let drawing = draw(&svg(shapes));
    assert_eq!(
        colors(&drawing),
        [Color::Surrounding, Color::Rgb([255, 0, 0])]
    );
    assert!(drawing.uses_surrounding_color());
    assert!(!draw(&svg("<path d='M0 0h5v5z'/>")).uses_surrounding_color());
}

#[test]
fn a_color_in_the_file_decides_what_current_color_is() {
    let shape = r#"<path fill="currentColor" d="M0 0h5v5z"/>"#;
    let group = svg(&format!(r##"<g color="#0a0b0c">{shape}</g>"##));
    assert_eq!(colors(&draw(&group)), [Color::Rgb([10, 11, 12])]);

    let root = svg(shape).replace("<svg", r##"<svg color="#0a0b0c""##);
    assert_eq!(colors(&draw(&root)), [Color::Rgb([10, 11, 12])]);
}

#[test]
fn lines_become_shapes() {
    let drawing = draw(&svg(r#"<path d="M1 5h8" stroke="blue" stroke-width="2"/>"#));
    let Some(Shape::Fill(fill)) = drawing.shapes.last() else {
        unreachable!()
    };
    let points = fill.path.steps().iter().filter_map(|step| match step {
        drawing::Step::MoveTo(point) | drawing::Step::LineTo(point) => Some(point[1]),
        _ => None,
    });
    let (top, bottom) = points.fold((f32::MAX, f32::MIN), |(top, bottom), y| {
        (top.min(y), bottom.max(y))
    });
    assert!((top - 4.0).abs() < 0.001 && (bottom - 6.0).abs() < 0.001);
}

#[test]
fn a_clip_with_several_shapes_becomes_a_mask() {
    let clipped = |clip: &str| {
        let shapes = r##"<g clip-path="url(#c)"><path d="M0 0h9v9z"/></g>"##;
        let drawing = draw(&svg(&format!(
            r#"<clipPath id="c">{clip}</clipPath>{shapes}"#
        )));
        match drawing.shapes.as_slice() {
            [Shape::Group(group)] => group.clone(),
            _ => unreachable!(),
        }
    };
    let one = clipped(r#"<path d="M0 0h5v5z"/>"#);
    assert!(one.clip.is_some() && one.mask.is_none());
    let two = clipped(r#"<path d="M0 0h5v5z"/><path d="M4 4h5v5z"/>"#);
    assert_eq!(two.mask.unwrap().kind, MaskKind::Alpha);
}

#[test]
fn content_that_cannot_be_shown_is_an_error() {
    let blur = r##"<filter id="b"><feGaussianBlur stdDeviation="2"/></filter><path filter="url(#b)" d="M0 0h5v5z"/>"##;
    let pattern = r##"<pattern id="p" width="2" height="2" patternUnits="userSpaceOnUse"><path d="M0 0h1v1z"/></pattern><path fill="url(#p)" d="M0 0h5v5z"/>"##;
    for content in [
        "<text>Hello</text>",
        r#"<image width="5" height="5" href="photo.png"/>"#,
        blur,
        pattern,
    ] {
        let result = Image::new(svg(content).as_bytes());
        assert!(
            matches!(result, Err(ImageError::UnsupportedSvg(_))),
            "{content}"
        );
    }
}

#[test]
fn damaged_files_are_errors() {
    for text in [
        "<svg",
        "<svg xmlns='http://www.w3.org/2000/svg' width='0'/>",
        "<html/>",
    ] {
        let result = Image::new(text.as_bytes());
        assert!(matches!(result, Err(ImageError::Damaged(_))), "{text}");
    }
    assert_eq!(Image::new(b"just text"), Err(ImageError::UnsupportedFormat));
}
