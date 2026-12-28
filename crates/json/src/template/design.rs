//! Reads the JSON of a design and finds the places for data in it.

use std::fmt::{self, Write};

use serde::Deserializer;
use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

use crate::template::pattern::{self, Path, Piece};
use crate::template::place::Place;
use crate::{ReadError, invalid};

pub(crate) const SHOW_IF: &str = "showIf";
const SHOW_UNLESS: &str = "showUnless";
pub(crate) const REPEAT: &str = "repeat";

/// The fields that only templates have.
pub(crate) const RULES: [&str; 3] = [SHOW_IF, SHOW_UNLESS, REPEAT];

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    /// Anything that is not a list or an object and has no place for data.
    Fixed(Value),
    Text(Pattern),
    List(Vec<Self>),
    Object(Object),
}

/// Text with places for data.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pattern {
    pub(crate) pieces: Vec<Piece>,
    /// Blank text is the same as none.
    pub(crate) is_optional: bool,
    /// Where it is in the design, such as `sections[0].children[2].text`.
    pub(crate) location: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Object {
    pub(crate) repeat: Option<Repeat>,
    /// All of them have to be met.
    pub(crate) conditions: Vec<Condition>,
    /// The type comes first, which makes errors more precise.
    pub(crate) fields: Vec<(String, Node)>,
}

/// Shows an object once for each item of a list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Repeat {
    /// What the item is called inside of the object.
    pub(crate) name: String,
    pub(crate) list: Path,
    pub(crate) location: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Condition {
    pub(crate) value: Path,
    /// Whether the value has to exist or has to be missing.
    pub(crate) has_to_exist: bool,
}

pub(crate) fn read(text: &str) -> Result<Node, ReadError> {
    let mut location = String::new();
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let reader = Reader {
        place: Place::Document,
        is_element: false,
        location: &mut location,
    };
    let design = reader.deserialize(&mut deserializer);
    design
        .and_then(|design| deserializer.end().map(|()| design))
        .map_err(|error| {
            let path = if location.is_empty() { "." } else { &location };
            invalid(path.to_owned(), &error)
        })
}

struct Reader<'l> {
    place: Place,
    /// Whether it is in a list, where it can be repeated.
    is_element: bool,
    /// After an error, this is the location of the mistake.
    location: &'l mut String,
}

impl<'de> DeserializeSeed<'de> for Reader<'_> {
    type Value = Node;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Node, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Reader<'_> {
    type Value = Node;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Node, E> {
        Ok(Node::Fixed(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Node, E> {
        Ok(Node::Fixed(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Node, E> {
        Ok(Node::Fixed(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Node, E> {
        Ok(Node::Fixed(value.into()))
    }

    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Fixed(Value::Null))
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Node, E> {
        if !pattern::has_braces(text) {
            return Ok(Node::Fixed(text.into()));
        }
        if !self.place.can_have_values() {
            return Err(E::custom(format!(
                "`{text}` is not possible here, only text that is content can have values from data"
            )));
        }
        if self.place == Place::Reference && !text.starts_with('#') {
            return Err(E::custom(format!(
                "`{text}` has to start with `#`, such as `#{{{{chapter.id}}}}`"
            )));
        }
        let pieces = pattern::parse(text).map_err(E::custom)?;
        Ok(match pieces.as_slice() {
            [Piece::Text(text)] => Node::Fixed(text.as_str().into()),
            _ => Node::Text(Pattern {
                pieces,
                is_optional: self.place == Place::OptionalText,
                location: self.location.clone(),
            }),
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Node, A::Error> {
        let mut nodes = Vec::new();
        let end = self.location.len();
        loop {
            // Writing to memory does not fail.
            let _ = write!(self.location, "[{}]", nodes.len());
            let element = list.next_element_seed(Reader {
                place: self.place.element(),
                is_element: true,
                location: self.location,
            })?;
            self.location.truncate(end);
            match element {
                Some(node) => nodes.push(node),
                None => return Ok(Node::List(nodes)),
            }
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
        let mut object = Object::default();
        let end = self.location.len();
        while let Some(name) = map.next_key::<String>()? {
            if end > 0 {
                self.location.push('.');
            }
            self.location.push_str(&name);
            if self.place.can_be_hidden() && RULES.contains(&name.as_str()) {
                let rule: String = map.next_value()?;
                object
                    .add_rule(&name, &rule, self.is_element, &self.location[..end])
                    .map_err(A::Error::custom)?;
            } else {
                let value = map.next_value_seed(Reader {
                    place: self.place.field(&name),
                    is_element: false,
                    location: self.location,
                })?;
                object.fields.push((name, value));
            }
            self.location.truncate(end);
        }
        object.check_names().map_err(A::Error::custom)?;
        if let Some(index) = object.fields.iter().position(|(name, _)| name == "type") {
            object.fields[..=index].rotate_right(1);
        }
        Ok(Node::Object(object))
    }
}

impl Object {
    fn add_rule(
        &mut self,
        kind: &str,
        text: &str,
        is_element: bool,
        location: &str,
    ) -> Result<(), String> {
        if kind == REPEAT {
            if !is_element {
                return Err("only something in a list can be repeated".to_owned());
            }
            let repeat = Repeat::parse(text, location)?;
            return match self.repeat.replace(repeat) {
                None => Ok(()),
                Some(_) => Err(format!("duplicate field `{kind}`")),
            };
        }
        let has_to_exist = kind == SHOW_IF;
        if (self.conditions.iter()).any(|other| other.has_to_exist == has_to_exist) {
            return Err(format!("duplicate field `{kind}`"));
        }
        self.conditions.push(Condition {
            value: Path::parse(text)?,
            has_to_exist,
        });
        Ok(())
    }

    /// Makes sure that nothing inside uses the name of the item again.
    fn check_names(&self) -> Result<(), String> {
        let Some(Repeat { name, .. }) = &self.repeat else {
            return Ok(());
        };
        let mut fields = self.fields.iter();
        match fields.find_map(|(_, node)| node.find_repeat(name)) {
            None => Ok(()),
            Some(inner) => Err(format!(
                "`{}` is repeated inside of this and also names its items `{name}`, choose \
                 another name",
                inner.location
            )),
        }
    }
}

impl Repeat {
    fn parse(text: &str, location: &str) -> Result<Self, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let parts = match words.as_slice() {
            [name, "in", list] if pattern::is_name(name) => Path::parse(list).ok().zip(Some(name)),
            _ => None,
        };
        let (list, name) = parts.ok_or_else(|| {
            format!("`{text}` does not say what to repeat, expected a form such as `item in items`")
        })?;
        Ok(Self {
            name: (*name).to_owned(),
            list,
            location: location.to_owned(),
        })
    }
}

impl Node {
    fn find_repeat(&self, name: &str) -> Option<&Repeat> {
        match self {
            Self::Fixed(_) | Self::Text(_) => None,
            Self::List(nodes) => nodes.iter().find_map(|node| node.find_repeat(name)),
            Self::Object(object) => {
                let own = object.repeat.iter().find(|repeat| repeat.name == name);
                let mut fields = object.fields.iter();
                own.or_else(|| fields.find_map(|(_, node)| node.find_repeat(name)))
            }
        }
    }
}
