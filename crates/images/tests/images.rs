#![allow(clippy::unwrap_used)]

use std::io::Read;

use flate2::read::ZlibDecoder;
use images::{Colors, Encoding, Image, ImageData, ImageError, Orientation, Pixels};

fn file(name: &str) -> Vec<u8> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/images/");
    std::fs::read(format!("{folder}{name}")).unwrap()
}

fn load(name: &str) -> Image {
    Image::new(&file(name)).unwrap()
}

fn pixels(name: &str) -> Pixels {
    match load(name).data() {
        ImageData::Pixels(pixels) => pixels.clone(),
        ImageData::Drawing(_) => unreachable!(),
    }
}

fn inflate(data: &[u8]) -> Vec<u8> {
    let mut inflated = Vec::new();
    ZlibDecoder::new(data).read_to_end(&mut inflated).unwrap();
    inflated
}

/// Reads rows that store the difference to the row above.
fn decode(data: &[u8], row_length: usize) -> Vec<Vec<u8>> {
    let mut rows = vec![vec![0; row_length]];
    for row in inflate(data).chunks(row_length + 1) {
        assert_eq!((row.len(), row[0]), (row_length + 1, 2));
        let above = &rows[rows.len() - 1];
        let add = |(difference, above): (&u8, &u8)| difference.wrapping_add(*above);
        rows.push(row[1..].iter().zip(above).map(add).collect());
    }
    rows.split_off(1)
}

/// The colors of five places, as Pillow reads them from the same files.
#[test]
fn converted_images_keep_their_pixels() {
    const PLACES: [(usize, usize); 5] = [(0, 0), (59, 0), (30, 20), (0, 39), (59, 39)];
    const COLORS: [[u8; 3]; 5] = [
        [255, 0, 0],
        [255, 0, 120],
        [129, 130, 120],
        [0, 255, 120],
        [0, 0, 255],
    ];
    const LOSS: u8 = 1;

    for name in ["alpha.png", "interlaced.png", "cmyk.jpg"] {
        let image = pixels(name);
        let rows = decode(&image.data, 60 * 3);
        assert_eq!(rows.len(), 40, "{name}");
        for ((x, y), expected) in PLACES.into_iter().zip(COLORS) {
            let found = &rows[y][x * 3..x * 3 + 3];
            let is_close = |(left, right): (&u8, &u8)| left.abs_diff(*right) <= LOSS;
            let is_same = found.iter().zip(&expected).all(is_close);
            assert!(is_same, "{name} at {x} {y}: {found:?} is not {expected:?}");
        }
    }

    let alpha = decode(&pixels("alpha.png").alpha.unwrap(), 60);
    let found = PLACES.map(|(x, y)| alpha[y][x]);
    assert_eq!(found, [0, 255, 129, 0, 255]);
}

#[test]
fn every_image_has_the_right_size() {
    for name in [
        "rgb.png",
        "gray.png",
        "gray16.png",
        "alpha.png",
        "palette.png",
        "palette-transparent.png",
        "interlaced.png",
        "rgb.jpg",
        "gray.jpg",
        "cmyk.jpg",
        "profile.jpg",
        "turned-3.jpg",
        "turned-5.jpg",
        "turned-6.jpg",
    ] {
        let image = load(name);
        assert_eq!((image.width(), image.height()), (60.0, 40.0), "{name}");
    }
}

#[test]
fn files_are_stored_as_they_are_when_a_pdf_can_hold_them() {
    let jpeg = pixels("rgb.jpg");
    assert_eq!(jpeg.encoding, Encoding::Jpeg);
    assert_eq!(jpeg.data, file("rgb.jpg"));

    let png = file("rgb.png");
    let stored = &pixels("rgb.png").data;
    assert!(
        png.windows(stored.len())
            .any(|part| part == stored.as_slice())
    );
    assert_eq!(inflate(stored).len(), 40 * (1 + 60 * 3));
}

#[test]
fn colors_keep_their_kind() {
    let colors = |name| pixels(name).colors;
    assert_eq!(colors("gray.png"), Colors::Gray);
    assert_eq!(colors("gray.jpg"), Colors::Gray);
    assert_eq!(colors("interlaced.png"), Colors::Rgb);
    assert!(matches!(colors("palette.png"), Colors::Palette(list) if list.len() == 48));
    assert_eq!(pixels("gray16.png").bits_per_channel, 16);
}

#[test]
fn colors_for_printing_become_rgb() {
    let image = pixels("cmyk.jpg");
    assert_eq!(image.colors, Colors::Rgb);
    assert_eq!(image.encoding, Encoding::Rows);
}

#[test]
fn transparency_is_stored_apart() {
    assert!(pixels("alpha.png").alpha.is_some());
    assert!(pixels("palette-transparent.png").alpha.is_some());
    assert!(pixels("rgb.png").alpha.is_none());
}

#[test]
fn an_opaque_image_has_no_transparency() {
    let encode = |pixels: &[u8]| {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 2, 1);
        encoder.set_color(png::ColorType::GrayscaleAlpha);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels).unwrap();
        writer.finish().unwrap();
        Image::new(&file).unwrap()
    };
    let has_alpha = |image: Image| match image.data() {
        ImageData::Pixels(pixels) => pixels.alpha.is_some(),
        ImageData::Drawing(_) => unreachable!(),
    };
    assert!(!has_alpha(encode(&[10, 255, 20, 255])));
    assert!(has_alpha(encode(&[10, 255, 20, 254])));
}

#[test]
fn photos_remember_how_the_camera_was_held() {
    let orientation = |name| pixels(name).orientation;
    let turned = |is_mirrored, quarter_turns| Orientation {
        is_mirrored,
        quarter_turns,
    };
    assert_eq!(orientation("rgb.jpg"), turned(false, 0));
    assert_eq!(orientation("turned-3.jpg"), turned(false, 2));
    assert_eq!(orientation("turned-5.jpg"), turned(true, 3));
    assert_eq!(orientation("turned-6.jpg"), turned(false, 1));

    // The entry has a number for the orientation, a type, a count and the value.
    let photo = file("turned-6.jpg");
    let is_entry = |bytes: &[u8]| {
        [&[1, 0x12, 0, 3], &[0x12, 1, 3, 0]].contains(&&bytes[..4].try_into().unwrap())
    };
    let entry = photo.windows(4).position(is_entry).unwrap();
    let value = entry + 8 + usize::from(photo[entry + 8] == 0);
    assert_eq!(photo[value], 6);
    let expected = [
        (1, turned(false, 0)),
        (2, turned(true, 0)),
        (4, turned(true, 2)),
        (7, turned(true, 1)),
        (8, turned(false, 3)),
        (9, turned(false, 0)),
    ];
    for (number, expected) in expected {
        let mut photo = photo.clone();
        photo[value] = number;
        let image = Image::new(&photo).unwrap();
        let ImageData::Pixels(pixels) = image.data() else {
            unreachable!()
        };
        assert_eq!(pixels.orientation, expected, "{number}");
    }
}

#[test]
fn an_image_without_pixels_is_damaged() {
    const WIDTH: usize = 16;
    for side in [WIDTH, WIDTH + 4] {
        let mut png = file("rgb.png");
        png[side..side + 4].fill(0);
        let checksum = crc(&png[12..29]);
        png[29..33].copy_from_slice(&checksum.to_be_bytes());
        assert!(matches!(Image::new(&png), Err(ImageError::Damaged(_))));
    }
}

#[test]
fn color_profiles_are_kept() {
    let profile = pixels("profile.jpg").profile.unwrap();
    let bytes = file("profile.jpg");
    let is_part = |part: &[u8]| part == profile.bytes();
    assert!(bytes.windows(profile.bytes().len()).any(is_part));
    assert_eq!(&profile.bytes()[36..40], b"acsp");
    assert!(pixels("rgb.jpg").profile.is_none());

    assert_eq!(pixels("profile.png").profile, Some(profile));
    assert!(pixels("rgb.png").profile.is_none());
}

#[test]
fn the_same_file_is_the_same_image() {
    assert_eq!(load("rgb.png"), load("rgb.png"));
    assert_ne!(load("rgb.png"), load("rgb.jpg"));
}

#[test]
fn other_files_are_rejected() {
    for bytes in [&b""[..], b"GIF89a", b"%PDF-1.7"] {
        assert_eq!(Image::new(bytes), Err(ImageError::UnsupportedFormat));
    }
}

#[test]
fn damaged_files_are_rejected() {
    for name in [
        "rgb.png",
        "alpha.png",
        "interlaced.png",
        "rgb.jpg",
        "cmyk.jpg",
    ] {
        let bytes = file(name);
        for length in [12, bytes.len() / 2, bytes.len() - 14] {
            let result = Image::new(&bytes[..length]);
            assert!(
                matches!(result, Err(ImageError::Damaged(_))),
                "{name} cut to {length} bytes: {result:?}"
            );
        }
    }
}

#[test]
fn huge_images_are_rejected_before_they_are_decoded() {
    let mut bytes = file("rgb.png");
    bytes[16..24].copy_from_slice(&[0, 1, 0, 0, 0, 1, 0, 0]);
    let checksum = crc(&bytes[12..29]).to_be_bytes();
    bytes[29..33].copy_from_slice(&checksum);
    assert_eq!(
        Image::new(&bytes),
        Err(ImageError::TooLarge {
            width: 65536,
            height: 65536
        })
    );
}

fn crc(bytes: &[u8]) -> u32 {
    let step = |value: u32| {
        if value & 1 == 1 {
            0xEDB8_8320 ^ (value >> 1)
        } else {
            value >> 1
        }
    };
    let update =
        |value: u32, &byte: &u8| (0..8).fold(value ^ u32::from(byte), |value, _| step(value));
    !bytes.iter().fold(!0, update)
}
