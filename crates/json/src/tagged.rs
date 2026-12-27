//! Reads objects whose field `type` says what they are.
//!
//! Serde can do this too, but then errors do not say where they are.

use std::fmt;
use std::vec::IntoIter;

use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeSeed, Error, IntoDeserializer, MapAccess, Visitor};
use serde::{Deserializer, de};
use serde_json::Value;

const TYPE: &str = "type";

/// Reads the fields that belong to a type.
pub(crate) trait Tagged<'de>: Sized {
    fn read<D: Deserializer<'de>>(kind: &str, fields: D) -> Result<Self, D::Error>;
}

pub(crate) struct TaggedVisitor<T>(pub(crate) std::marker::PhantomData<T>);

impl<'de, T: Tagged<'de>> Visitor<'de> for TaggedVisitor<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object with a `type`")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<T, A::Error> {
        let mut early = Vec::new();
        while let Some(name) = map.next_key::<String>()? {
            if name == TYPE {
                let kind: String = map.next_value()?;
                let fields = Fields {
                    early: early.into_iter(),
                    current: None,
                    rest: map,
                };
                return T::read(&kind, MapAccessDeserializer::new(fields));
            }
            early.push((name, map.next_value()?));
        }
        Err(A::Error::missing_field(TYPE))
    }
}

/// The fields that came before the type, and then the others.
struct Fields<A> {
    early: IntoIter<(String, Value)>,
    /// The field whose name was read but not its value.
    current: Option<(String, Value)>,
    rest: A,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Fields<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        self.current = self.early.next();
        match &self.current {
            Some((name, _)) => seed
                .deserialize(name.as_str().into_deserializer())
                .map(Some),
            None => self.rest.next_key_seed(seed),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        let Some((name, value)) = self.current.take() else {
            return self.rest.next_value_seed(seed);
        };
        let mut track = serde_path_to_error::Track::new();
        let value = serde_path_to_error::Deserializer::new(value, &mut track);
        seed.deserialize(value).map_err(|error| {
            let inner = track.path().to_string();
            let path = match inner.as_str() {
                "." => name,
                list if list.starts_with('[') => format!("{name}{list}"),
                field => format!("{name}.{field}"),
            };
            de::Error::custom(format!("`{path}`: {error}"))
        })
    }
}
