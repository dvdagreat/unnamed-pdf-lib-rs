use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::{
    ColorProfile, Colors, Encoding, ImageError, Orientation, Prepared, check_size, compress_rows,
    id_of,
};

const START: &[u8] = &[0xFF, 0xD8, 0xFF];
const END: [u8; 2] = [0xFF, 0xD9];

pub(crate) fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(START)
}

/// PDF can store JPEG files as they are, except those with colors for printing.
pub(crate) fn prepare(bytes: &[u8]) -> Result<Prepared, ImageError> {
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
    decoder.decode_headers().map_err(damaged)?;
    let info = decoder
        .info()
        .ok_or_else(|| ImageError::Damaged("it has no size".to_owned()))?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    check_size(width, height)?;
    if !bytes.windows(END.len()).rev().any(|pair| pair == END) {
        return Err(ImageError::Damaged("its end is missing".to_owned()));
    }

    let orientation = decoder
        .exif()
        .and_then(|exif| read_orientation(exif))
        .unwrap_or_default();
    let (colors, channels) = match info.components {
        1 => (Colors::Gray, 1),
        3 => (Colors::Rgb, 3),
        _ => return convert_to_rgb(bytes, width, height, orientation),
    };
    Ok(Prepared {
        id: id_of(bytes),
        width,
        height,
        bits_per_channel: 8,
        colors,
        profile: decoder
            .icc_profile()
            .and_then(|profile| ColorProfile::new(profile, channels)),
        encoding: Encoding::Jpeg,
        data: bytes.to_vec(),
        alpha: None,
        orientation,
    })
}

/// PDF/A does not allow CMYK and RGB colors in the same document.
fn convert_to_rgb(
    bytes: &[u8],
    width: u32,
    height: u32,
    orientation: Orientation,
) -> Result<Prepared, ImageError> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let pixels = JpegDecoder::new_with_options(ZCursor::new(bytes), options)
        .decode()
        .map_err(damaged)?;
    Ok(Prepared {
        id: id_of(bytes),
        width,
        height,
        bits_per_channel: 8,
        colors: Colors::Rgb,
        profile: None,
        encoding: Encoding::Rows,
        data: compress_rows(&pixels, width as usize * 3),
        alpha: None,
        orientation,
    })
}

/// Reads the orientation from Exif data, which is laid out like a TIFF file.
fn read_orientation(exif: &[u8]) -> Option<Orientation> {
    const ORIENTATION: u16 = 0x0112;
    const ENTRY_LENGTH: usize = 12;

    let is_little_endian = exif.starts_with(b"II");
    let read_u16 = |offset: usize| -> Option<u16> {
        let bytes = exif.get(offset..offset.checked_add(2)?)?.try_into().ok()?;
        Some(if is_little_endian {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    };
    let read_u32 = |offset: usize| -> Option<u32> {
        let bytes = exif.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
        Some(if is_little_endian {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    };

    let directory = usize::try_from(read_u32(4)?).ok()?;
    let count = usize::from(read_u16(directory)?);
    let entry = (0..count)
        .map(|index| directory + 2 + index * ENTRY_LENGTH)
        .find(|&entry| read_u16(entry) == Some(ORIENTATION))?;
    let (is_mirrored, quarter_turns) = match read_u16(entry + 8)? {
        2 => (true, 0),
        3 => (false, 2),
        4 => (true, 2),
        5 => (true, 3),
        6 => (false, 1),
        7 => (true, 1),
        8 => (false, 3),
        _ => (false, 0),
    };
    Some(Orientation {
        is_mirrored,
        quarter_turns,
    })
}

#[allow(clippy::needless_pass_by_value)]
fn damaged(error: zune_jpeg::errors::DecodeErrors) -> ImageError {
    ImageError::Damaged(error.to_string())
}
