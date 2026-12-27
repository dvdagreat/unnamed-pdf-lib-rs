//! Font files that can be compiled into a program.
//!
//! Each family is a feature with the same name. The fonts are licensed under
//! the SIL Open Font License, which is next to the font files.

/// The files of one font family.
#[derive(Clone, Copy, Debug)]
pub struct FamilyFiles {
    pub name: &'static str,
    pub regular: &'static [u8],
    pub bold: &'static [u8],
    pub italic: &'static [u8],
    pub bold_italic: &'static [u8],
}

#[cfg(feature = "inter")]
pub const INTER: FamilyFiles = FamilyFiles {
    name: "Inter",
    regular: include_bytes!("../assets/inter/Inter-Regular.ttf"),
    bold: include_bytes!("../assets/inter/Inter-Bold.ttf"),
    italic: include_bytes!("../assets/inter/Inter-Italic.ttf"),
    bold_italic: include_bytes!("../assets/inter/Inter-BoldItalic.ttf"),
};

#[cfg(feature = "noto-sans")]
pub const NOTO_SANS: FamilyFiles = FamilyFiles {
    name: "Noto Sans",
    regular: include_bytes!("../assets/noto-sans/NotoSans-Regular.ttf"),
    bold: include_bytes!("../assets/noto-sans/NotoSans-Bold.ttf"),
    italic: include_bytes!("../assets/noto-sans/NotoSans-Italic.ttf"),
    bold_italic: include_bytes!("../assets/noto-sans/NotoSans-BoldItalic.ttf"),
};

/// Noto Color Emoji with shapes instead of pixels, so it is sharp at any size.
#[cfg(feature = "emoji")]
pub const EMOJI: &[u8] = include_bytes!("../assets/noto-color-emoji/NotoColorEmoji.ttf");
