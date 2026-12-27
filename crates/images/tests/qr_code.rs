#![allow(clippy::unwrap_used)]

use drawing::{Drawing, Shape, Step};
use images::{ErrorCorrection, Image, ImageData, ImageError};

const PIXELS_PER_UNIT: f32 = 2.0;

fn draw(text: &str, correction: ErrorCorrection) -> Drawing {
    match Image::qr_code(text, correction).unwrap().data() {
        ImageData::Drawing(drawing) => drawing.clone(),
        ImageData::Pixels(_) => unreachable!(),
    }
}

/// The opposite corners of all rectangles.
fn squares(drawing: &Drawing) -> Vec<([f32; 2], [f32; 2])> {
    let [Shape::Fill(fill)] = drawing.shapes.as_slice() else {
        unreachable!()
    };
    let corners = |steps: &[Step]| match steps {
        [Step::MoveTo(first), _, Step::LineTo(opposite), ..] => (*first, *opposite),
        _ => unreachable!(),
    };
    fill.path.steps().chunks(5).map(corners).collect()
}

/// Draws the code as pixels and reads it like a phone does.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn scan(drawing: &Drawing) -> (String, u16) {
    let side = (drawing.bounds.width() * PIXELS_PER_UNIT) as usize;
    let squares = squares(drawing);
    let is_dark = |x: usize, y: usize| {
        let point = [x, y].map(|place| (place as f32 + 0.5) / PIXELS_PER_UNIT);
        squares.iter().any(|(min, max)| {
            (min[0]..max[0]).contains(&point[0]) && (min[1]..max[1]).contains(&point[1])
        })
    };
    let brightness = |x, y| if is_dark(x, y) { 0 } else { 255 };
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(side, side, brightness);
    let (details, text) = image.detect_grids()[0].decode().unwrap();
    (text, details.ecc_level)
}

#[test]
fn codes_can_be_scanned() {
    for text in ["https://example.com", "0123456789", "नमस्ते 👋", " "] {
        for level in [ErrorCorrection::Low, ErrorCorrection::High] {
            assert_eq!(scan(&draw(text, level)).0, text);
        }
    }
}

#[test]
fn long_texts_use_less_error_correction() {
    // The numbers of the levels in the QR code standard.
    const LOW: u16 = 1;
    const MEDIUM: u16 = 0;

    let (text, level) = scan(&draw(&"a".repeat(2500), ErrorCorrection::High));
    assert_eq!((text.len(), level), (2500, LOW));
    assert_eq!(scan(&draw("a", ErrorCorrection::Medium)).1, MEDIUM);
}

#[test]
fn a_text_that_does_not_fit_is_an_error() {
    let image = Image::qr_code(&"a".repeat(3000), ErrorCorrection::Low);
    assert_eq!(image, Err(ImageError::QrCodeTextTooLong));
}

#[test]
fn four_modules_on_each_side_are_empty() {
    let drawing = draw("a", ErrorCorrection::Medium);
    let modules = 21.0 + 8.0;
    let border = 4.0 * drawing.bounds.width() / modules;
    let squares = squares(&drawing);
    let smallest = squares
        .iter()
        .map(|(min, _)| min[0])
        .fold(f32::MAX, f32::min);
    let largest = squares.iter().map(|(_, max)| max[0]).fold(0.0, f32::max);
    assert!((smallest - border).abs() < 0.01);
    assert!((drawing.bounds.width() - largest - border).abs() < 0.01);
}

#[test]
fn the_same_code_has_the_same_id() {
    let id = |text, level| Image::qr_code(text, level).unwrap().id();
    let low = ErrorCorrection::Low;
    assert_eq!(id("a", low), id("a", low));
    assert_ne!(id("a", low), id("b", low));
    assert_ne!(id("a", low), id("a", ErrorCorrection::High));
}
