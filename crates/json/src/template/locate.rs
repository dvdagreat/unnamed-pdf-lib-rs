//! Finds the line of a mistake that was found after the text was read.

use std::fmt;

use serde::de::{DeserializeSeed, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_path_to_error::{Path, Segment};

/// The line and column where the value at `path` ends.
pub(crate) fn end_of(path: &Path, text: &str) -> (usize, usize) {
    let steps: Vec<&Segment> = path.iter().collect();
    let mut deserializer = serde_json::Deserializer::from_str(text);
    match (Finder { steps: &steps }).deserialize(&mut deserializer) {
        Err(stop) if stop.line() > 0 => (stop.line(), stop.column()),
        _ => end_of_text(text),
    }
}

fn end_of_text(text: &str) -> (usize, usize) {
    let text = text.trim_end();
    let last = text.lines().last().unwrap_or_default();
    (text.lines().count(), last.len())
}

/// Stops with an error behind the value, because errors know where they are.
struct Finder<'p> {
    steps: &'p [&'p Segment],
}

fn stop<E: Error>() -> E {
    E::custom("found")
}

impl<'de> DeserializeSeed<'de> for Finder<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        if self.steps.is_empty() {
            IgnoredAny::deserialize(deserializer)?;
            return Err(stop());
        }
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Finder<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a list or an object")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<(), A::Error> {
        if let Some((Segment::Seq { index }, steps)) = self.steps.split_first() {
            for _ in 0..*index {
                list.next_element::<IgnoredAny>()?;
            }
            list.next_element_seed(Finder { steps })?;
        }
        Err(stop())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        if let Some((Segment::Map { key }, steps)) = self.steps.split_first() {
            while let Some(name) = map.next_key::<String>()? {
                if name == *key {
                    map.next_value_seed(Finder { steps })?;
                }
                map.next_value::<IgnoredAny>()?;
            }
        }
        Err(stop())
    }
}
