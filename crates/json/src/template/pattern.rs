//! Text with places for values, such as `Dear {{customer.name}}`.

use std::fmt;

const OPEN: &str = "{{";
const CLOSE: &str = "}}";

/// The way to a value in the data, such as `customer.name` or `items.0.name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Path {
    pub(crate) first: String,
    pub(crate) rest: Vec<String>,
}

impl Path {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let mut names = text.split('.');
        let first = names.next().unwrap_or_default().to_owned();
        let rest: Vec<String> = names.map(str::to_owned).collect();
        if is_name(&first) && rest.iter().all(|name| is_name(name)) {
            Ok(Self { first, rest })
        } else {
            Err(format!(
                "`{text}` is not the name of a value, expected a form such as `customer.name`"
            ))
        }
    }
}

impl fmt::Display for Path {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.first)?;
        self.rest
            .iter()
            .try_for_each(|name| write!(formatter, ".{name}"))
    }
}

/// Names can be in any language. Punctuation is not allowed, so that a
/// mistake is not taken for a name.
pub(crate) fn is_name(text: &str) -> bool {
    let is_allowed = |character: char| {
        matches!(character, '_' | '-')
            || !(character.is_ascii_punctuation()
                || character.is_whitespace()
                || character.is_control())
    };
    !text.is_empty() && text.chars().all(is_allowed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(String),
    Value(Path),
}

pub(crate) fn has_braces(text: &str) -> bool {
    text.contains(OPEN)
}

/// Splits text into fixed parts and values. Four opening braces stand for two
/// that are text.
pub(crate) fn parse(mut text: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    while let Some((before, after)) = text.split_once(OPEN) {
        add_text(&mut pieces, before);
        if let Some(after) = after.strip_prefix(OPEN) {
            add_text(&mut pieces, OPEN);
            text = after;
            continue;
        }
        let (name, after) = after.split_once(CLOSE).ok_or_else(|| {
            format!("`{OPEN}{after}` has no `{CLOSE}`, write `{OPEN}{OPEN}` for braces as text")
        })?;
        pieces.push(Piece::Value(Path::parse(name)?));
        text = after;
    }
    add_text(&mut pieces, text);
    Ok(pieces)
}

fn add_text(pieces: &mut Vec<Piece>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Piece::Text(last)) = pieces.last_mut() {
        last.push_str(text);
    } else {
        pieces.push(Piece::Text(text.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::{Path, Piece, parse};

    fn show(text: &str) -> String {
        let show = |piece: &Piece| match piece {
            Piece::Text(text) => format!("[{text}]"),
            Piece::Value(path) => format!("<{path}>"),
        };
        parse(text).unwrap().iter().map(show).collect()
    }

    #[test]
    fn values_can_be_anywhere_in_text() {
        for (text, expected) in [
            ("", ""),
            ("plain", "[plain]"),
            ("{{a}}", "<a>"),
            ("Dear {{ a.b }}, hi", "[Dear ]<a.b>[, hi]"),
            ("{{a}}{{b.0.c}}", "<a><b.0.c>"),
            (
                "{{ग्राहक.नाम}} {{vat-number_2}}",
                "<ग्राहक.नाम>[ ]<vat-number_2>",
            ),
        ] {
            assert_eq!(show(text), expected, "{text}");
        }
    }

    #[test]
    fn braces_can_be_text() {
        for (text, expected) in [
            ("{ } }} {", "[{ } }} {]"),
            ("{{{{", "[{{]"),
            ("{{{{name}}", "[{{name}}]"),
            ("{{{{{{a}}}}", "[{{]<a>[}}]"),
            ("a{{{{b", "[a{{b]"),
        ] {
            assert_eq!(show(text), expected, "{text}");
        }
    }

    #[test]
    fn broken_values_are_errors() {
        for text in [
            "{{",
            "a {{b",
            "{{}}",
            "{{ }}",
            "{{.a}}",
            "{{a.}}",
            "{{a..b}}",
            "{{a b}}",
            "{{a. b}}",
            "{{a|b}}",
            "{{#a}}",
            "{{{a}}}",
            "{{a}} {{b}",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn paths_are_shown_as_they_are_written() {
        let path = Path::parse(" items.0.name ").unwrap();
        assert_eq!(path.to_string(), "items.0.name");
    }
}
