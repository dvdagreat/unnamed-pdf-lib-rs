use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Limits, Transformations};

use crate::{
    ColorProfile, Colors, Encoding, ImageError, Orientation, Prepared, check_size, compress_rows,
    id_of,
};

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(crate) fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(SIGNATURE)
}

pub(crate) fn prepare(bytes: &[u8]) -> Result<Prepared, ImageError> {
    let mut decoder = Decoder::new_with_limits(
        Cursor::new(bytes),
        Limits {
            bytes: usize::try_from(crate::PIXEL_LIMIT * 8).unwrap_or(usize::MAX),
        },
    );
    let info = decoder.read_header_info().map_err(damaged)?;
    check_size(info.width, info.height)?;

    let is_ready_for_pdf = !info.interlaced
        && matches!(
            info.color_type,
            ColorType::Grayscale | ColorType::Rgb | ColorType::Indexed
        );
    if is_ready_for_pdf && let Some(prepared) = reuse(bytes)? {
        return Ok(prepared);
    }
    convert(bytes, decoder)
}

/// PDF can store the compressed pixels of a PNG file as they are, unless some are transparent.
fn reuse(bytes: &[u8]) -> Result<Option<Prepared>, ImageError> {
    let mut reader = Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(damaged)?;
    let info = reader.info();
    if info.trns.is_some() {
        return Ok(None);
    }
    let (colors, channels) = match (info.color_type, &info.palette) {
        (ColorType::Grayscale, _) => (Colors::Gray, 1),
        (ColorType::Rgb, _) => (Colors::Rgb, 3),
        (ColorType::Indexed, Some(palette)) => (Colors::Palette(palette.to_vec()), 3),
        _ => return Err(ImageError::Damaged("it has no palette".to_owned())),
    };
    let prepared = Prepared {
        id: id_of(bytes),
        width: info.width,
        height: info.height,
        bits_per_channel: info.bit_depth as u8,
        colors,
        profile: profile(info.icc_profile.as_deref(), channels),
        encoding: Encoding::Rows,
        data: pixel_chunks(bytes),
        alpha: None,
        orientation: Orientation::default(),
    };
    // Viewers would show a damaged image as an empty space, so all of it is read once.
    while reader.next_row().map_err(damaged)?.is_some() {}
    Ok(Some(prepared))
}

/// Joins the parts of the file that hold compressed pixels.
fn pixel_chunks(bytes: &[u8]) -> Vec<u8> {
    const LENGTH_AND_TYPE: usize = 8;
    const CHECKSUM: usize = 4;

    let mut data = Vec::with_capacity(bytes.len());
    let mut rest = &bytes[SIGNATURE.len()..];
    while let Some((head, body)) = rest.split_at_checked(LENGTH_AND_TYPE) {
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let Some(content) = body.get(..length) else {
            break;
        };
        if &head[4..] == b"IDAT" {
            data.extend(content);
        }
        rest = body.get(length + CHECKSUM..).unwrap_or_default();
    }
    data
}

/// Decodes the image and separates colors and transparency.
fn convert(bytes: &[u8], mut decoder: Decoder<Cursor<&[u8]>>) -> Result<Prepared, ImageError> {
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(damaged)?;
    let length = reader
        .output_buffer_size()
        .ok_or_else(|| ImageError::Damaged("its size is not valid".to_owned()))?;
    let mut pixels = vec![0; length];
    let frame = reader.next_frame(&mut pixels).map_err(damaged)?;
    pixels.truncate(frame.buffer_size());
    debug_assert_eq!(frame.bit_depth, BitDepth::Eight);

    let (colors, color_channels, has_alpha) = match frame.color_type {
        ColorType::Grayscale => (Colors::Gray, 1, false),
        ColorType::GrayscaleAlpha => (Colors::Gray, 1, true),
        ColorType::Rgba => (Colors::Rgb, 3, true),
        ColorType::Rgb | ColorType::Indexed => (Colors::Rgb, 3, false),
    };
    let (pixels, alpha) = if has_alpha {
        separate_alpha(&pixels, color_channels)
    } else {
        (pixels, None)
    };
    let width = frame.width as usize;
    Ok(Prepared {
        id: id_of(bytes),
        width: frame.width,
        height: frame.height,
        bits_per_channel: 8,
        colors,
        profile: profile(reader.info().icc_profile.as_deref(), color_channels),
        encoding: Encoding::Rows,
        data: compress_rows(&pixels, width * color_channels),
        alpha: alpha.map(|alpha| compress_rows(&alpha, width)),
        orientation: Orientation::default(),
    })
}

/// Returns no transparency when every pixel is opaque.
fn separate_alpha(pixels: &[u8], color_channels: usize) -> (Vec<u8>, Option<Vec<u8>>) {
    let count = pixels.len() / (color_channels + 1);
    let mut colors = Vec::with_capacity(count * color_channels);
    let mut alpha = Vec::with_capacity(count);
    for pixel in pixels.chunks_exact(color_channels + 1) {
        colors.extend(&pixel[..color_channels]);
        alpha.push(pixel[color_channels]);
    }
    let is_opaque = alpha.iter().all(|&value| value == u8::MAX);
    (colors, (!is_opaque).then_some(alpha))
}

fn profile(bytes: Option<&[u8]>, channels: usize) -> Option<ColorProfile> {
    ColorProfile::new(bytes?.to_vec(), channels)
}

#[allow(clippy::needless_pass_by_value)]
fn damaged(error: png::DecodingError) -> ImageError {
    ImageError::Damaged(error.to_string())
}
