//! Prepares images for embedding in a PDF.
//!
//! All work happens when an image is loaded, so using it cannot fail later.

mod jpeg;
mod png;
mod profile;

use std::fmt;
use std::io::Write;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use xxhash_rust::xxh3::xxh3_128;

pub use profile::ColorProfile;

/// Larger images are rejected, because a small file can hold a huge image.
const PIXEL_LIMIT: u64 = 100_000_000;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ImageError {
    #[error("the data is not a PNG or JPEG image")]
    UnsupportedFormat,

    #[error("the image is damaged: {0}")]
    Damaged(String),

    #[error("the image has {width} x {height} pixels, which is more than {PIXEL_LIMIT} in total")]
    TooLarge { width: u32, height: u32 },
}

/// A PNG or JPEG image. Copies share the same data.
#[derive(Clone)]
pub struct Image(Arc<Prepared>);

/// An image in the form that a PDF stores it.
#[derive(Debug, PartialEq)]
pub struct Prepared {
    /// The same for images that were loaded from the same bytes.
    pub id: u128,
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
    /// Loads a PNG or JPEG file.
    pub fn new(bytes: &[u8]) -> Result<Self, ImageError> {
        let prepared = if png::is_png(bytes) {
            png::prepare(bytes)?
        } else if jpeg::is_jpeg(bytes) {
            jpeg::prepare(bytes)?
        } else {
            return Err(ImageError::UnsupportedFormat);
        };
        Ok(Self(Arc::new(prepared)))
    }

    /// Width in pixels when the image is the right way up.
    pub fn width(&self) -> u32 {
        if self.is_on_its_side() {
            self.0.height
        } else {
            self.0.width
        }
    }

    /// Height in pixels when the image is the right way up.
    pub fn height(&self) -> u32 {
        if self.is_on_its_side() {
            self.0.width
        } else {
            self.0.height
        }
    }

    pub fn prepared(&self) -> &Prepared {
        &self.0
    }

    fn is_on_its_side(&self) -> bool {
        self.0.orientation.quarter_turns % 2 == 1
    }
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
    if u64::from(width) * u64::from(height) > PIXEL_LIMIT {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

fn id_of(bytes: &[u8]) -> u128 {
    xxh3_128(bytes)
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
