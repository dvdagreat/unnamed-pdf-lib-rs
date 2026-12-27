use drawing::{Bounds, Color, Drawing, Fill, Paint, Path, Shape};
use qrcode::{Color as Module, EcLevel, QrCode};

use crate::ImageError;

/// How much of a QR code can be dirty or covered so that it still works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ErrorCorrection {
    /// About 7 percent.
    Low,
    /// About 15 percent.
    #[default]
    Medium,
    /// About 25 percent.
    Quartile,
    /// About 30 percent.
    High,
}

/// Scanners need this many empty modules on each side.
const QUIET_ZONE: usize = 4;

/// The size of a module in CSS pixels, which is about 0.7 mm.
const MODULE_SIZE: f32 = 2.5;

/// Draws the squares of a QR code. If the text does not fit, it uses less error correction.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn draw(text: &str, correction: ErrorCorrection) -> Result<Drawing, ImageError> {
    let code = levels_from(correction)
        .iter()
        .find_map(|&level| QrCode::with_error_correction_level(text, level).ok())
        .ok_or(ImageError::QrCodeTextTooLong)?;
    let width = code.width();
    let modules = code.to_colors();

    let mut path = Path::new();
    for (row, modules) in modules.chunks(width).enumerate() {
        let mut column = 0;
        for group in modules.chunk_by(|left, right| left == right) {
            if group[0] == Module::Dark {
                let corner = |column: usize, row: usize| {
                    [column + QUIET_ZONE, row + QUIET_ZONE].map(|place| place as f32 * MODULE_SIZE)
                };
                path.add_rect(corner(column, row), corner(column + group.len(), row + 1));
            }
            column += group.len();
        }
    }
    let side = (width + 2 * QUIET_ZONE) as f32 * MODULE_SIZE;
    Ok(Drawing {
        bounds: Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: side,
            max_y: side,
        },
        shapes: vec![Shape::Fill(Fill {
            path,
            is_even_odd: false,
            paint: Paint::Color(Color::Surrounding),
            opacity: 1.0,
        })],
    })
}

/// The level and all lower ones, which leave more space for text.
const fn levels_from(correction: ErrorCorrection) -> &'static [EcLevel] {
    match correction {
        ErrorCorrection::Low => &[EcLevel::L],
        ErrorCorrection::Medium => &[EcLevel::M, EcLevel::L],
        ErrorCorrection::Quartile => &[EcLevel::Q, EcLevel::M, EcLevel::L],
        ErrorCorrection::High => &[EcLevel::H, EcLevel::Q, EcLevel::M, EcLevel::L],
    }
}
