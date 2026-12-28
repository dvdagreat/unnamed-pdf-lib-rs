//! Reads a design as if its data were written into it.
//!
//! The filled design never exists as JSON. It goes straight into the types of
//! the format, which keeps long lists cheap.

use std::cell::RefCell;
use std::collections::HashSet;

use ::document::{DataProblem, DataUse};
use serde::de::value::{MapDeserializer, SeqDeserializer};
use serde::de::{IntoDeserializer, Visitor};
use serde::{Deserializer, forward_to_deserialize_any};
use serde_json::{Error, Value};

use crate::template::data::Data;
use crate::template::design::{Condition, Node, Object, Pattern, Repeat};
use crate::template::pattern::{Path, Piece};
use crate::template::scope::{Item, Scope};

/// What checking a design without data uses for lists.
const SAMPLE_ITEMS: &[Data<'static>] = &[Data::Null];
const SAMPLE_TEXT: &str = "sample";

pub(crate) fn fill<'a, 'r>(
    design: &'a Node,
    scope: Scope<'a>,
    report: &'r Report,
) -> Filled<'a, 'r> {
    let context = Context { scope, report };
    context.fill(design).unwrap_or(Filled::Fixed(&Value::Null))
}

/// A part of the design together with the data for it.
pub(crate) enum Filled<'a, 'r> {
    Fixed(&'a Value),
    Text(String),
    List(&'a [Node], Context<'a, 'r>),
    Object(&'a Object, Context<'a, 'r>),
}

#[derive(Clone)]
pub(crate) struct Context<'a, 'r> {
    scope: Scope<'a>,
    report: &'r Report,
}

impl<'a, 'r> Context<'a, 'r> {
    /// Returns nothing for what is hidden or left out.
    fn fill(&self, node: &'a Node) -> Option<Filled<'a, 'r>> {
        match node {
            Node::Fixed(value) => Some(Filled::Fixed(value)),
            Node::Text(pattern) => self.text(pattern).map(Filled::Text),
            Node::List(nodes) => Some(Filled::List(nodes, self.clone())),
            Node::Object(object) => {
                let is_shown = object.conditions.iter().all(|rule| self.is_met(rule));
                is_shown.then(|| Filled::Object(object, self.clone()))
            }
        }
    }

    /// Fills an element of a list, once for each item if it is repeated.
    fn fill_element(self, node: &'a Node) -> impl Iterator<Item = Filled<'a, 'r>> {
        let object = match node {
            Node::Object(object) => Some(object),
            _ => None,
        };
        let repeat = object.and_then(|object| object.repeat.as_ref());
        let once = repeat.is_none().then(|| self.clone());
        let items = object.map_or(&[][..], |object| self.items(object));
        let repeated = items.iter().enumerate().filter_map(move |(index, value)| {
            Some(Self {
                scope: self.scope.inside(repeat?, index, value),
                report: self.report,
            })
        });
        once.into_iter()
            .chain(repeated)
            .filter_map(|context| context.fill(node))
    }

    fn items(&self, object: &'a Object) -> &'a [Data<'a>] {
        let Some(repeat) = &object.repeat else {
            return &[];
        };
        if self.scope.is_sample() {
            return SAMPLE_ITEMS;
        }
        if !self.can_show_items(&object.conditions, repeat) {
            return &[];
        }
        let problem = match self.scope.find(&repeat.list) {
            Some(Data::List(items)) => return items,
            Some(Data::Null) => return &[],
            Some(_) => Kind::NotList,
            None => Kind::Missing,
        };
        self.report(problem, &repeat.list, &repeat.location);
        &[]
    }

    /// Checks what does not depend on the item, so that a list which is not
    /// needed is not reported as missing.
    fn can_show_items(&self, conditions: &[Condition], repeat: &Repeat) -> bool {
        conditions
            .iter()
            .filter(|condition| condition.value.first != repeat.name)
            .all(|condition| self.is_met(condition))
    }

    fn is_met(&self, condition: &Condition) -> bool {
        let exists = |path| self.scope.find(path).is_some_and(Data::exists);
        self.scope.is_sample() || exists(&condition.value) == condition.has_to_exist
    }

    fn text(&self, pattern: &Pattern) -> Option<String> {
        let mut text = String::new();
        for piece in &pattern.pieces {
            text.push_str(match piece {
                Piece::Text(text) => text,
                Piece::Value(path) => self.value(path, &pattern.location),
            });
        }
        (!text.is_empty() || !pattern.is_optional).then_some(text)
    }

    fn value(&self, path: &Path, location: &str) -> &'a str {
        if self.scope.is_sample() {
            return SAMPLE_TEXT;
        }
        let problem = match self.scope.find(path) {
            Some(Data::Text(text)) => return text,
            Some(Data::Number(number)) => return number,
            Some(Data::Boolean(true)) => return "true",
            Some(Data::Boolean(false)) => return "false",
            Some(Data::Null) => return "",
            Some(Data::List(_) | Data::Object(_)) => Kind::NotText,
            None => Kind::Missing,
        };
        self.report(problem, path, location);
        ""
    }

    fn report(&self, kind: Kind, path: &Path, location: &str) {
        self.report.add(kind, path, &self.scope, location);
    }
}

/// Collects what the data lacks. Every value appears once, however many places
/// and items have the same problem.
#[derive(Default)]
pub(crate) struct Report(RefCell<Vec<Entry>>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Missing,
    NotText,
    NotList,
}

struct Entry {
    kind: Kind,
    value: Path,
    /// The repeated list that the value belongs to.
    list: Option<Path>,
    /// The addresses of the items that have the problem.
    items: HashSet<usize>,
    first_path: String,
    locations: Vec<String>,
}

impl Report {
    fn add(&self, kind: Kind, value: &Path, scope: &Scope<'_>, location: &str) {
        let item = scope.item_of(value);
        let list = item.map(Item::list);
        let is_same = |entry: &Entry| {
            entry.kind == kind && entry.value == *value && entry.list.as_ref() == list
        };
        let mut entries = self.0.borrow_mut();
        let index = entries.iter().position(is_same).unwrap_or_else(|| {
            entries.push(Entry {
                kind,
                value: value.clone(),
                list: list.cloned(),
                items: HashSet::new(),
                first_path: scope.full_path(value),
                locations: Vec::new(),
            });
            entries.len() - 1
        });
        let entry = &mut entries[index];
        entry.items.extend(item.map(Item::address));
        if !entry.locations.iter().any(|known| known == location) {
            entry.locations.push(location.to_owned());
        }
    }

    pub(crate) fn into_problems(self) -> Vec<DataProblem> {
        self.0.into_inner().into_iter().map(Into::into).collect()
    }
}

impl From<Entry> for DataProblem {
    fn from(entry: Entry) -> Self {
        let found = DataUse {
            name: entry.value.to_string(),
            path: entry.first_path,
            items: entry.items.len(),
            places: entry.locations,
        };
        match entry.kind {
            Kind::Missing => Self::Missing(found),
            Kind::NotText => Self::NotText(found),
            Kind::NotList => Self::NotList(found),
        }
    }
}

impl<'de> IntoDeserializer<'de, Error> for Filled<'de, '_> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for Filled<'de, '_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self {
            Self::Fixed(value) => value.deserialize_any(visitor),
            Self::Text(text) => visitor.visit_string(text),
            Self::List(nodes, context) => {
                let elements = nodes
                    .iter()
                    .flat_map(move |node| context.clone().fill_element(node));
                visitor.visit_seq(SeqDeserializer::new(elements))
            }
            Self::Object(object, context) => {
                let fields = object.fields.iter().filter_map(move |(name, node)| {
                    context.fill(node).map(|filled| (name.as_str(), filled))
                });
                visitor.visit_map(MapDeserializer::new(fields))
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self {
            Self::Fixed(Value::Null) => visitor.visit_none(),
            filled => visitor.visit_some(filled),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        match self {
            Self::Fixed(value) => value.deserialize_enum(name, variants, visitor),
            filled => filled.deserialize_any(visitor),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}
