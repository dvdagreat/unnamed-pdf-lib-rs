//! Saved documents that every later version has to read the same way.
//!
//! The files belong to version 1 of the format, so they may get additions but
//! no other changes.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use serde_json::{Map, Value};

const EVERY_FIELD: &str = include_str!("contract/every-field.json");
const DEFAULTS: &str = include_str!("contract/defaults.json");
const DEFAULTS_WRITTEN_OUT: &str = include_str!("contract/defaults-written-out.json");
const SHORT_FORMS: &str = include_str!("contract/short-forms.json");
const LONG_FORMS: &str = include_str!("contract/long-forms.json");

const TEMPLATE: &str = include_str!("contract/template.json");
const TEMPLATE_DATA: &str = include_str!("contract/template-data.json");
const TEMPLATE_FILLED: &str = include_str!("contract/template-filled.json");

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn every_field_keeps_its_meaning() {
    let document = json::read(EVERY_FIELD).unwrap();
    let written = json::write(&document).unwrap();
    let saved = serde_json::to_string_pretty(&parse(EVERY_FIELD)).unwrap();
    let written = serde_json::to_string_pretty(&parse(&written)).unwrap();
    for (written, saved) in written.lines().zip(saved.lines()) {
        assert_eq!(written, saved);
    }
    assert_eq!(written, saved);
}

#[test]
fn fields_that_are_left_out_keep_their_defaults() {
    let written_out = json::read(DEFAULTS_WRITTEN_OUT).unwrap();
    assert_eq!(json::read(DEFAULTS).unwrap(), written_out);
}

#[test]
fn short_and_long_forms_mean_the_same() {
    assert_eq!(
        json::read(SHORT_FORMS).unwrap(),
        json::read(LONG_FORMS).unwrap()
    );
}

#[test]
fn a_template_with_data_gives_the_same_document() {
    let template = json::Template::read(TEMPLATE).unwrap();
    let filled = template.fill(&parse(TEMPLATE_DATA)).unwrap();
    let expected = json::read(TEMPLATE_FILLED).unwrap();
    let show = |document| json::write(document).unwrap();
    for (filled, expected) in show(&filled).lines().zip(show(&expected).lines()) {
        assert_eq!(filled, expected);
    }
    assert_eq!(filled, expected);
}

/// The fields that only templates have can be in every place where the schema has them.
#[test]
fn the_template_has_every_rule_in_every_place() {
    let schema = parse(json::TEMPLATE_SCHEMA);
    let mut coverage = Coverage {
        definitions: &schema["$defs"],
        used: BTreeSet::new(),
    };
    assert!(coverage.visit("Document", &schema, &parse(TEMPLATE)));

    let documents = parse(json::SCHEMA);
    let mut missing = Vec::new();
    for (name, definition) in coverage.definitions.as_object().unwrap() {
        let known = names_in(name, &documents["$defs"][name]);
        let added = names_in(name, definition)
            .difference(&known)
            .cloned()
            .collect();
        missing.extend(coverage.missing(added));
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

/// New fields fail here until one of the files has them.
#[test]
fn the_files_have_every_field_and_value_of_the_format() {
    let schema = parse(json::SCHEMA);
    let mut coverage = Coverage {
        definitions: &schema["$defs"],
        used: BTreeSet::new(),
    };
    for text in [EVERY_FIELD, DEFAULTS_WRITTEN_OUT, SHORT_FORMS, LONG_FORMS] {
        assert!(coverage.visit("Document", &schema, &parse(text)));
    }

    let mut all = names_in("Document", &schema);
    for (name, definition) in coverage.definitions.as_object().unwrap() {
        all.extend(names_in(name, definition));
    }
    let missing = coverage.missing(all);
    assert!(missing.is_empty(), "{missing:#?}");
}

struct Coverage<'a> {
    definitions: &'a Value,
    /// Fields and values with the part of the format that they belong to.
    used: BTreeSet<String>,
}

impl Coverage<'_> {
    fn missing(&self, names: BTreeSet<String>) -> Vec<String> {
        names
            .into_iter()
            .filter(|name| !self.used.contains(name))
            .collect()
    }

    /// Notes what `value` uses and returns whether it fits the schema.
    fn visit(&mut self, name: &str, schema: &Value, value: &Value) -> bool {
        if let Some(reference) = schema["$ref"].as_str() {
            let name = reference.rsplit('/').next().unwrap();
            let definition = &self.definitions[name];
            return self.visit(name, definition, value);
        }
        for key in ["oneOf", "anyOf"] {
            if let Some(options) = schema[key].as_array() {
                return options.iter().any(|option| self.visit(name, option, value));
            }
        }
        match value {
            Value::Object(fields) => self.visit_fields(name, schema, fields),
            Value::Array(items) => {
                has_type(schema, "array")
                    && items
                        .iter()
                        .all(|item| self.visit(name, &schema["items"], item))
            }
            Value::String(text) => self.visit_text(name, schema, text),
            Value::Bool(_) => has_type(schema, "boolean"),
            Value::Number(_) => has_type(schema, "number") || has_type(schema, "integer"),
            Value::Null => has_type(schema, "null"),
        }
    }

    fn visit_fields(&mut self, name: &str, schema: &Value, fields: &Map<String, Value>) -> bool {
        let Some(properties) = schema["properties"].as_object() else {
            return false;
        };
        let name = name_of_variant(name, schema);
        let is_type_right = properties
            .get("type")
            .is_none_or(|kind| fields.get("type") == Some(&kind["const"]));
        let are_known = fields.keys().all(|field| properties.contains_key(field));
        if !is_type_right || !are_known {
            return false;
        }
        fields.iter().all(|(field, value)| {
            self.used.insert(format!("{name}.{field}"));
            field == "type" || self.visit(&name, &properties[field], value)
        })
    }

    fn visit_text(&mut self, name: &str, schema: &Value, text: &str) -> bool {
        if let Some(values) = schema["enum"].as_array() {
            let is_known = values.iter().any(|value| value == text);
            if is_known {
                self.used.insert(format!("{name}: {text}"));
            }
            return is_known;
        }
        has_type(schema, "string")
    }
}

fn has_type(schema: &Value, name: &str) -> bool {
    match &schema["type"] {
        Value::Array(names) => names.iter().any(|found| found == name),
        found => found == name,
    }
}

/// All components share one definition, so their type makes the name unique.
fn name_of_variant(name: &str, schema: &Value) -> String {
    match schema["properties"]["type"]["const"].as_str() {
        Some(kind) => format!("{name} {kind}"),
        None => name.to_owned(),
    }
}

/// The fields and values of a definition, without those that it refers to.
fn names_in(name: &str, schema: &Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for key in ["oneOf", "anyOf"] {
        for option in schema[key].as_array().into_iter().flatten() {
            names.extend(names_in(name, option));
        }
    }
    let fields = schema["properties"].as_object().into_iter().flatten();
    let variant = name_of_variant(name, schema);
    names.extend(fields.map(|(field, _)| format!("{variant}.{field}")));
    let values = schema["enum"].as_array().into_iter().flatten();
    names.extend(values.filter_map(|value| Some(format!("{name}: {}", value.as_str()?))));
    names
}
