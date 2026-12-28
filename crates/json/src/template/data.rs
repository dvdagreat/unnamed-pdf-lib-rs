//! The data that a template is filled with.

use std::borrow::Cow;
use std::fmt;

use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

/// Deeper data could need more stack than a thread has.
const DEPTH_LIMIT: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Data<'t> {
    Null,
    Boolean(bool),
    /// As the JSON writes it, because reading and writing a number can change it.
    Number(&'t str),
    Text(Cow<'t, str>),
    List(Vec<Self>),
    /// Sorted by name, which needs less memory than a map.
    Object(Vec<(Cow<'t, str>, Self)>),
}

/// Text that is only copied if it has escaped characters.
#[derive(Deserialize)]
struct Borrowed<'t>(#[serde(borrow)] Cow<'t, str>);

/// The fields of an object whose values are not read yet.
struct Fields<'t>(Vec<(Cow<'t, str>, &'t RawValue)>);

impl<'de> Deserialize<'de> for Fields<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldsVisitor;

        impl<'de> Visitor<'de> for FieldsVisitor {
            type Value = Fields<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields<'de>, A::Error> {
                let mut fields = Vec::new();
                while let Some((Borrowed(name), value)) = map.next_entry()? {
                    fields.push((name, value));
                }
                Ok(Fields(fields))
            }
        }

        deserializer.deserialize_map(FieldsVisitor)
    }
}

impl<'t> Data<'t> {
    pub(crate) fn read(json: &'t str) -> Result<Self, serde_json::Error> {
        Self::from_raw(serde_json::from_str(json)?, 0)
    }

    fn from_raw(value: &'t RawValue, depth: usize) -> Result<Self, serde_json::Error> {
        if depth > DEPTH_LIMIT {
            let message = format!("it is nested more than {DEPTH_LIMIT} levels deep");
            return Err(serde_json::Error::custom(message));
        }
        let inside = |value| Self::from_raw(value, depth + 1);
        let json = value.get();
        Ok(match json.as_bytes().first() {
            Some(b'{') => {
                let Fields(mut fields) = serde_json::from_str(json)?;
                fields.sort_by(|(left, _), (right, _)| left.cmp(right));
                let read = |(name, value)| Ok((name, inside(value)?));
                Self::Object(fields.into_iter().map(read).collect::<Result<_, _>>()?)
            }
            Some(b'[') => {
                let items: Vec<&'t RawValue> = serde_json::from_str(json)?;
                Self::List(items.into_iter().map(inside).collect::<Result<_, _>>()?)
            }
            Some(b'"') => Self::Text(serde_json::from_str::<Borrowed<'t>>(json)?.0),
            Some(b't') => Self::Boolean(true),
            Some(b'f') => Self::Boolean(false),
            Some(b'n') | None => Self::Null,
            Some(_) => Self::Number(json),
        })
    }

    /// Nothing inside of null is missing, because null is left blank on purpose.
    pub(crate) fn get(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Null => Some(self),
            Self::Object(fields) => {
                let index = fields.binary_search_by(|(field, _)| field.as_ref().cmp(name));
                index.ok().map(|index| &fields[index].1)
            }
            Self::List(items) if name.bytes().all(|byte| byte.is_ascii_digit()) => {
                items.get(name.parse::<usize>().ok()?)
            }
            _ => None,
        }
    }

    /// Whether `showIf` shows something. Zero counts as a value.
    pub(crate) fn exists(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Boolean(value) => *value,
            Self::Number(_) => true,
            Self::Text(text) => !text.is_empty(),
            Self::List(items) => !items.is_empty(),
            Self::Object(fields) => !fields.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Data;

    #[test]
    fn numbers_stay_as_they_are_written() {
        for number in [
            "0",
            "-0.0",
            "1.10",
            "196540.80",
            "1e3",
            "123456789012345678901",
        ] {
            assert_eq!(Data::read(number).unwrap(), Data::Number(number));
        }
    }

    #[test]
    fn values_exist_unless_they_are_empty() {
        for json in ["0", "true", "\" \"", "[null]", "{\"a\": null}"] {
            assert!(Data::read(json).unwrap().exists(), "{json}");
        }
        for json in ["null", "false", "\"\"", "[]", "{}"] {
            assert!(!Data::read(json).unwrap().exists(), "{json}");
        }
    }

    #[test]
    fn very_deep_data_is_an_error() {
        let nested = |depth| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(Data::read(&nested(100)).is_ok());
        assert!(Data::read(&nested(100_000)).is_err());
    }
}
