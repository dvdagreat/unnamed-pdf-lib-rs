use std::str::FromStr;

/// An sRGB color with alpha. Alpha 255 is opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, u8::MAX)
    }

    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    #[must_use]
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self { alpha, ..self }
    }

    pub const fn is_invisible(self) -> bool {
        self.alpha == 0
    }

    pub const fn is_opaque(self) -> bool {
        self.alpha == u8::MAX
    }

    pub fn if_visible(self) -> Option<Self> {
        (!self.is_invisible()).then_some(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a color, expected #rgb, #rgba, #rrggbb or #rrggbbaa")]
pub struct ParseColorError(String);

/// Reads CSS hex notation.
impl FromStr for Color {
    type Err = ParseColorError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_hex(text).ok_or_else(|| ParseColorError(text.to_owned()))
    }
}

fn parse_hex(text: &str) -> Option<Color> {
    let digits = text
        .strip_prefix('#')?
        .chars()
        .map(|digit| {
            digit
                .to_digit(16)
                .and_then(|value| u8::try_from(value).ok())
        })
        .collect::<Option<Vec<u8>>>()?;

    let short = |digit: u8| digit * 17;
    let long = |high: u8, low: u8| high * 16 + low;

    match *digits.as_slice() {
        [r, g, b] => Some(Color::rgb(short(r), short(g), short(b))),
        [r, g, b, a] => Some(Color::rgba(short(r), short(g), short(b), short(a))),
        [r1, r2, g1, g2, b1, b2] => Some(Color::rgb(long(r1, r2), long(g1, g2), long(b1, b2))),
        [r1, r2, g1, g2, b1, b2, a1, a2] => Some(Color::rgba(
            long(r1, r2),
            long(g1, g2),
            long(b1, b2),
            long(a1, a2),
        )),
        _ => None,
    }
}

#[cfg(kani)]
mod proofs {
    use super::{Color, parse_hex};

    #[kani::proof]
    #[kani::unwind(11)]
    fn any_short_text_is_a_color_or_none() {
        let bytes: [u8; 9] = kani::any();
        let length: usize = kani::any();
        kani::assume(length <= bytes.len() && bytes.is_ascii());
        if let Ok(text) = std::str::from_utf8(&bytes[..length]) {
            let color = parse_hex(text);
            assert!(color.is_none() || matches!(length, 4 | 5 | 7 | 9));
        }
    }

    #[kani::proof]
    #[kani::unwind(11)]
    fn every_color_can_be_read() {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let channels: [u8; 4] = kani::any();
        let mut bytes = [b'#'; 9];
        for (index, channel) in channels.into_iter().enumerate() {
            bytes[2 * index + 1] = DIGITS[usize::from(channel >> 4)];
            bytes[2 * index + 2] = DIGITS[usize::from(channel & 15)];
        }
        let [red, green, blue, alpha] = channels;
        let color = std::str::from_utf8(&bytes).ok().and_then(parse_hex);
        assert_eq!(color, Some(Color::rgba(red, green, blue, alpha)));
    }
}
