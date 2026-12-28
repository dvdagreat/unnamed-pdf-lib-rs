//! Turns the schema of documents into the schema of templates.

use schemars::Schema;
use serde_json::{Map, Value, json};

use crate::template::design::{REPEAT, RULES, SHOW_IF};
use crate::template::place::Place;

/// Anything but spaces and punctuation other than `_` and `-`.
const NAME: &str = r"[^\s!-,./:-@\[-^`{-~]+";

pub(crate) fn extend(schema: Schema) -> Schema {
    let mut schema = Value::from(schema);
    let definitions = match schema.get_mut("$defs") {
        Some(Value::Object(definitions)) => std::mem::take(definitions),
        _ => Map::new(),
    };
    let mut extender = Extender {
        definitions,
        finished: Vec::new(),
    };
    extender.visit(&mut schema, Place::Document);
    schema["title"] = "Template".into();
    schema["description"] = "A design in version 1 of the format with places for data, such as \
        `{{customer.name}}` in text."
        .into();
    schema["$defs"] = Value::Object(extender.definitions);
    schema.try_into().unwrap_or_default()
}

struct Extender {
    definitions: Map<String, Value>,
    /// Names of definitions, which can refer to themselves.
    finished: Vec<String>,
}

impl Extender {
    fn visit(&mut self, schema: &mut Value, place: Place) {
        if let Some(reference) = schema["$ref"].as_str() {
            self.visit_definition(reference.rsplit('/').next().unwrap_or_default(), place);
        }
        for key in ["oneOf", "anyOf"] {
            let options = schema.get_mut(key).and_then(Value::as_array_mut);
            for option in options.into_iter().flatten() {
                self.visit(option, place);
            }
        }
        if let Some(items) = schema.get_mut("items") {
            self.visit(items, place.element());
        }
        if let Some(fields) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            self.visit_fields(fields, place);
        }
        if is_free_text(schema) && !place.can_have_values() {
            schema["not"] = json!({ "pattern": r"\{\{" });
        }
    }

    fn visit_definition(&mut self, name: &str, place: Place) {
        if self.finished.iter().any(|finished| finished == name) {
            return;
        }
        self.finished.push(name.to_owned());
        if let Some(mut definition) = self.definitions.get_mut(name).map(Value::take) {
            self.visit(&mut definition, place);
            self.definitions.insert(name.to_owned(), definition);
        }
    }

    fn visit_fields(&mut self, fields: &mut Map<String, Value>, place: Place) {
        for (name, field) in fields.iter_mut() {
            let place = place.field(name);
            self.visit(field, place);
            if place == Place::Component && field["type"] != "array" {
                field["not"] = json!({ "type": "object", "required": [REPEAT] });
            }
        }
        if place.can_be_hidden() {
            // A document has only one watermark.
            let is_single = place == Place::Watermark;
            for name in RULES
                .into_iter()
                .filter(|&name| !(is_single && name == REPEAT))
            {
                fields.insert(name.to_owned(), describe_rule(name));
            }
        }
    }
}

fn describe_rule(name: &str) -> Value {
    let path = format!(r"{NAME}(\.{NAME})*");
    let (description, pattern, example) = match name {
        REPEAT => (
            "Shows this once for each item of a list in the data.",
            format!(r"^\s*{NAME}\s+in\s+{path}\s*$"),
            "item in items",
        ),
        SHOW_IF => (
            "Shows this only if the data has the value.",
            format!(r"^\s*{path}\s*$"),
            "customer.vatNumber",
        ),
        _ => (
            "Shows this only if the data does not have the value.",
            format!(r"^\s*{path}\s*$"),
            "customer.vatNumber",
        ),
    };
    json!({
        "description": description,
        "type": "string",
        "pattern": pattern,
        "examples": [example],
    })
}

fn is_free_text(schema: &Value) -> bool {
    let is_text = match &schema["type"] {
        Value::Array(types) => types.iter().any(|kind| kind == "string"),
        kind => kind == "string",
    };
    let is_limited = ["pattern", "enum", "const"]
        .iter()
        .any(|key| !schema[*key].is_null());
    is_text && !is_limited
}
