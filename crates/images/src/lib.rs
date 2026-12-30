//! Prepares images for embedding in a PDF.
//!
//! All work happens when an image is loaded, so using it cannot fail later.

mod jpeg;
mod png;
mod profile;
mod qr_code;
#[cfg(feature = "svg")]
mod svg;

use std::fmt;
use std::io::Write;
use std::sync::Arc;

use drawing::Drawing;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use xxhash_rust::xxh3::xxh3_128;

pub use qr_code::ErrorCorrection;

pub use profile::ColorProfile;

/// Larger images are rejected, because a small file can hold a huge image.
const PIXEL_LIMIT: u64 = 100_000_000;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ImageError {
    #[error("the data is not a PNG, JPEG or SVG image")]
    UnsupportedFormat,

    #[error("the image is an SVG file, which needs the feature `svg`")]
    SvgNotEnabled,

    #[error("the text is too long for a QR code")]
    QrCodeTextTooLong,

    #[error("the SVG file uses {0}, which cannot be shown")]
    UnsupportedSvg(&'static str),

    #[error("the image is damaged: {0}")]
    Damaged(String),

    #[error("the image has {width} x {height} pixels, which is more than {PIXEL_LIMIT} in total")]
    TooLarge { width: u32, height: u32 },
}

/// A PNG, JPEG or SVG image. Copies share the same data.
///
/// SVG images need the feature `svg`.
#[derive(Clone)]
pub struct Image(Arc<Content>);

struct Content {
    id: u128,
    data: ImageData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImageData {
    Pixels(Pixels),
    Drawing(Drawing),
}

/// Pixels in the form that a PDF stores them.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub bits_per_channel: u8,
    pub colors: Colors,
    pub profile: Option<ColorProfile>,
    pub encoding: Encoding,
    pub data: Vec<u8>,
    /// One byte for each pixel, compressed like [`Encoding::Rows`] with one channel.
    pub alpha: Option<Vec<u8>>,
    pub orientation: Orientation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Colors {
    Gray,
    Rgb,
    /// Each pixel is a position in this list of RGB values.
    Palette(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Jpeg,
    /// Deflated rows that each start with a PNG filter type.
    Rows,
}

/// How a camera was held. The stored image has to be turned or mirrored to look right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orientation {
    /// Applied before turning.
    pub is_mirrored: bool,
    /// Turns of 90 degrees clockwise.
    pub quarter_turns: u8,
}

impl Image {
    /// Loads a PNG, JPEG or SVG file.
    pub fn new(bytes: &[u8]) -> Result<Self, ImageError> {
        let data = if png::is_png(bytes) {
            ImageData::Pixels(png::prepare(bytes)?)
        } else if jpeg::is_jpeg(bytes) {
            ImageData::Pixels(jpeg::prepare(bytes)?)
        } else {
            ImageData::Drawing(read_drawing(bytes)?)
        };
        Ok(Self(Arc::new(Content {
            id: xxh3_128(bytes),
            data,
        })))
    }

    /// Draws a QR code in the color of the surrounding text.
    ///
    /// It has the empty border that scanners need. If the text is too long, it
    /// uses less error correction.
    pub fn qr_code(text: &str, correction: ErrorCorrection) -> Result<Self, ImageError> {
        let name = format!("{correction:?} {text}");
        Ok(Self(Arc::new(Content {
            id: xxh3_128(name.as_bytes()),
            data: ImageData::Drawing(qr_code::draw(text, correction)?),
        })))
    }

    /// Width in CSS pixels when the image is the right way up.
    pub fn width(&self) -> f32 {
        self.size().0
    }

    /// Height in CSS pixels when the image is the right way up.
    pub fn height(&self) -> f32 {
        self.size().1
    }

    /// The same for images that were loaded from the same bytes.
    pub fn id(&self) -> u128 {
        self.0.id
    }

    pub fn data(&self) -> &ImageData {
        &self.0.data
    }

    #[allow(clippy::cast_precision_loss)]
    fn size(&self) -> (f32, f32) {
        match &self.0.data {
            ImageData::Pixels(pixels) => {
                let (width, height) = (pixels.width as f32, pixels.height as f32);
                if pixels.orientation.quarter_turns % 2 == 1 {
                    (height, width)
                } else {
                    (width, height)
                }
            }
            ImageData::Drawing(drawing) => (drawing.bounds.width(), drawing.bounds.height()),
        }
    }
}

fn read_drawing(bytes: &[u8]) -> Result<Drawing, ImageError> {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let text = text.trim_start_matches('\u{FEFF}').trim_start();
    if !text.starts_with('<') {
        return Err(ImageError::UnsupportedFormat);
    }
    #[cfg(feature = "svg")]
    return svg::read(text);
    #[cfg(not(feature = "svg"))]
    Err(ImageError::SvgNotEnabled)
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Image({} x {})", self.width(), self.height())
    }
}

fn check_size(width: u32, height: u32) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::Damaged("it has no pixels".to_owned()));
    }
    if u64::from(width.wrapping_mul(height)) > PIXEL_LIMIT {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

/// Compresses rows of pixels after subtracting the row above, which makes most images smaller.
fn compress_rows(pixels: &[u8], row_length: usize) -> Vec<u8> {
    const DIFFERENCE_TO_ROW_ABOVE: u8 = 2;

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    let mut above = vec![0; row_length];
    let mut filtered = Vec::with_capacity(row_length + 1);
    for row in pixels.chunks_exact(row_length) {
        filtered.clear();
        filtered.push(DIFFERENCE_TO_ROW_ABOVE);
        filtered.extend(
            row.iter()
                .zip(&above)
                .map(|(now, up)| now.wrapping_sub(*up)),
        );
        // Writing to memory does not fail.
        let _ = encoder.write_all(&filtered);
        above.copy_from_slice(row);
    }
    encoder.finish().unwrap_or_default()
}

#[cfg(kani)]
mod proofs {
    use super::{PIXEL_LIMIT, check_size};

    #[kani::proof]
    fn accepted_sizes_are_within_the_limit() {
        let (width, height): (u32, u32) = kani::any();
        if check_size(width, height).is_ok() {
            assert!(width > 0 && height > 0);
            assert!(u64::from(width) <= PIXEL_LIMIT / u64::from(height));
        }
    }
}
