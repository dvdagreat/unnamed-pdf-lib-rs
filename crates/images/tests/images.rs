#![allow(clippy::unwrap_used)]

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
}

#[test]
fn color_profiles_are_kept() {
    assert!(pixels("profile.jpg").profile.is_some());
    assert!(pixels("rgb.jpg").profile.is_none());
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
