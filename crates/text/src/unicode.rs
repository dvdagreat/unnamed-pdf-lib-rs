use icu_properties::CodePointSetData;
use icu_properties::props::EmojiPresentation;

/// Prepares text for shaping: one kind of line break and no control characters.
///
/// Tabs and other control characters have no glyphs, so they become spaces.
pub(crate) fn normalize(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                normalized.push('\n');
            }
            '\n' | '\u{85}' | '\u{2028}' | '\u{2029}' => normalized.push('\n'),
            control if control.is_control() => normalized.push(' '),
            other => normalized.push(other),
        }
    }
    normalized
}

/// Characters that change how neighbors look but need no glyph of their own.
pub(crate) fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{AD}'
            | '\u{34F}'
            | '\u{61C}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Whether a character with everything that belongs to it is shown as an emoji.
///
/// Some characters, such as a heart, are emoji only when an invisible
/// character after them says so.
pub(crate) fn is_emoji(cluster: &str) -> bool {
    const SHOW_AS_TEXT: char = '\u{FE0E}';
    const SHOW_AS_EMOJI: char = '\u{FE0F}';

    let has_emoji = || {
        let emoji = CodePointSetData::new::<EmojiPresentation>();
        cluster.chars().any(|character| emoji.contains(character))
    };
    cluster.contains(SHOW_AS_EMOJI) || (!cluster.contains(SHOW_AS_TEXT) && has_emoji())
}

/// Whether the first letter that has a direction is written from right to left.
pub fn is_right_to_left(text: &str) -> bool {
    unicode_bidi::get_base_direction(text) == unicode_bidi::Direction::Rtl
}

/// Spaces that stretch when a line is justified.
pub(crate) fn is_word_space(character: char) -> bool {
    matches!(character, ' ' | '\u{A0}')
}
