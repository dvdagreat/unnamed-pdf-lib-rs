//! Templates that are filled and rendered. `PROPTEST_CASES` sets how many
//! random ones are tried.
#![allow(clippy::unwrap_used)]

use std::sync::LazyLock;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use serde_json::{Value, json as value};
use unnamed_pdf::json::{self, Template};
use unnamed_pdf::{
    DataProblem, Document, Fonts, Output, ProblemKind, RenderError, bundled, render, render_strict,
};

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    Fonts::new()
        .family(bundled::inter().unwrap())
        .emoji(bundled::emoji().unwrap())
});

/// Renders components on one page with this data.
fn fill(children: &Value, data: &Value) -> Output {
    let page = value!({ "size": "A5", "margin": "10mm" });
    let sections = value!([{ "page": page, "children": children }]);
    let design = value!({ "version": 1, "title": "Test", "language": "en", "sections": sections });
    let document = Template::read(&design.to_string()).unwrap().fill(data);
    render(&document.unwrap(), &FONTS).unwrap()
}

fn problems(children: &Value, data: &Value) -> Vec<String> {
    let problems = fill(children, data).problems;
    problems.iter().map(ToString::to_string).collect()
}

#[test]
fn missing_values_are_problems_of_the_output() {
    let design = r#"{"version": 1, "sections": [{"page": {"size": "A5"}, "children": [
        {"type": "paragraph", "text": "{{name}}"}
    ]}]}"#;
    let document = Template::read(design).unwrap().fill(&value!({})).unwrap();
    let [DataProblem::Missing(missing)] = document.data_problems.as_slice() else {
        unreachable!("{:?}", document.data_problems);
    };
    let expected = ProblemKind::Data(DataProblem::Missing(missing.clone()));
    assert_eq!(
        render(&document, &FONTS).unwrap().problems[0].kind,
        expected
    );
    let Err(RenderError::Content(problems)) = render_strict(&document, &FONTS) else {
        unreachable!("the value is missing");
    };
    assert_eq!(
        problems[0].to_string(),
        "the data has no value for `name`, used at `sections[0].children[0].text`"
    );
}

#[test]
fn an_empty_document_still_has_a_page() {
    let design = r#"{"version": 1, "sections": [{"page": {"size": "A5"}, "repeat": "a in b"}]}"#;
    let document = Template::read(design).unwrap().fill(&value!({ "b": [] }));
    let output = render(&document.unwrap(), &FONTS).unwrap();
    let file = lopdf::Document::load_mem(&output.bytes).unwrap();
    assert_eq!(file.get_pages().len(), 1);
    assert_eq!(output.problems.len(), 1);
}

#[test]
fn a_section_can_be_repeated_for_each_employee() {
    let design = r#"{"version": 1, "sections": [{
        "repeat": "employee in employees",
        "page": {"size": "A5"},
        "children": [{"type": "heading", "text": "{{employee.name}}"}]
    }]}"#;
    let names = ["Asha", "Boris", "Chen"].map(|name| value!({ "name": name }));
    let document = Template::read(design)
        .unwrap()
        .fill(&value!({ "employees": names }))
        .unwrap();
    let output = render_strict(&document, &FONTS).unwrap();
    let file = lopdf::Document::load_mem(&output.bytes).unwrap();
    assert_eq!(file.get_pages().len(), 3);
}

/// None of these is an error, and the ones that change what is shown are reported.
#[test]
fn values_that_do_not_work_are_reported() {
    let picture = value!([{ "type": "image", "name": "{{a}}", "description": "Logo" }]);
    assert_eq!(
        problems(&picture, &value!({ "a": "other" })),
        ["the document has no image with the name `other`"]
    );
    let code = value!([{ "type": "qrCode", "text": "{{a}}" }]);
    assert_eq!(
        problems(&code, &value!({ "a": "x".repeat(5000) })),
        ["the text is too long for a QR code, so it is left out"]
    );
    let link = value!([{ "type": "paragraph", "text": "a", "link": "{{a}}" }]);
    for (address, problem) in [
        ("#other", "no component has this id"),
        ("javascript:alert(1)", "could run code"),
        (" ", "is empty"),
    ] {
        let found = problems(&link, &value!({ "a": address }));
        assert!(
            found.len() == 1 && found[0].contains(problem),
            "{found:?} for {address}"
        );
    }
    for address in ["", "not an address", "https://example.com/ü \"(\\"] {
        let found = problems(&link, &value!({ "a": address }));
        assert!(found.is_empty(), "{found:?}");
    }
}

#[test]
fn links_lead_to_repeated_components() {
    let children = value!([
        { "type": "paragraph", "repeat": "chapter in chapters", "text": "{{chapter.id}}", "link": "#chapter-{{chapter.id}}" },
        { "type": "heading", "repeat": "chapter in chapters", "text": "{{chapter.id}}", "id": "chapter-{{chapter.id}}" },
    ]);
    let chapters: Vec<Value> = (0..5).map(|id| value!({ "id": id })).collect();
    let output = fill(&children, &value!({ "chapters": chapters }));
    assert_eq!(output.problems, []);
    // The second chapter has the id of the first, and the first one counts.
    let output = fill(
        &children,
        &value!({ "chapters": [{ "id": 1 }, { "id": 1 }] }),
    );
    assert_eq!(output.problems, []);
}

#[test]
fn tables_work_with_any_number_of_rows() {
    let table = value!([{
        "type": "table",
        "header": [
            { "cells": ["Item", "Amount"] },
            { "repeat": "note in notes", "cells": [{ "columnSpan": 2, "children": [{ "type": "paragraph", "text": "{{note}}" }] }] },
        ],
        "rows": [
            { "repeat": "item in items", "cells": [
                { "rowSpan": 2, "columnSpan": 2, "children": [{ "type": "paragraph", "text": "{{item}}" }] },
                "{{item}}",
            ] },
            { "showIf": "total", "cells": ["Total", "{{total}}"] },
        ],
    }]);
    for (notes, items) in [(0, 0), (0, 1), (1, 0), (2, 3), (60, 0), (3, 300)] {
        let data = value!({ "notes": vec!["a"; notes], "items": vec!["b"; items], "total": null });
        fill(&table, &data);
    }
    let hidden = value!([{ "type": "table", "rows": [{ "showIf": "a", "cells": ["a"] }] }]);
    assert_eq!(fill(&hidden, &value!({})).problems, []);
    let hidden = value!([{ "type": "list", "items": [{ "showIf": "a", "children": [] }] }]);
    assert_eq!(fill(&hidden, &value!({})).problems, []);
    let hidden = value!([{ "type": "paragraph", "text": [{ "showIf": "a", "text": "a" }] }]);
    assert_eq!(fill(&hidden, &value!({})).problems, []);
}

/// A change of a design that makes it a template, if it is in the right place.
#[derive(Clone, Debug)]
enum Edit {
    /// Puts a value into any text.
    Value(Index, &'static str),
    /// Adds a field to any object.
    Rule(Index, &'static str, String),
}

const PATHS: [&str; 10] = [
    "a", "b.a", "list", "list.0.a", "b.list", "x", "x.a", "x.list", "y", "y.a",
];

fn edit() -> impl Strategy<Value = Edit> {
    let path = || select(PATHS.as_slice());
    let names = select(vec!["x", "y", "z"]);
    let lists = select(vec!["list", "b.list", "x.list", "y.list"]);
    prop_oneof![
        3 => (any::<Index>(), path()).prop_map(|(place, path)| Edit::Value(place, path)),
        1 => (any::<Index>(), select(vec!["showIf", "showUnless"]), path())
            .prop_map(|(place, rule, path)| Edit::Rule(place, rule, path.to_owned())),
        2 => (any::<Index>(), names, lists)
            .prop_map(|(place, name, list)| Edit::Rule(place, "repeat", format!("{name} in {list}"))),
    ]
}

fn data() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        1 => Just(Value::Null),
        1 => any::<bool>().prop_map(Value::from),
        1 => any::<i32>().prop_map(Value::from),
        4 => testing::text().prop_map(Value::from),
        1 => Just(value!("https://example.com")),
        1 => Just(value!("{{a}}")),
    ];
    let inside = leaf.prop_recursive(3, 24, 3, |inner| {
        let fields = (
            inner.clone(),
            inner.clone(),
            vec(inner.clone(), 0..4),
            0..8_u8,
        );
        prop_oneof![
            1 => vec(inner, 0..4).prop_map(Value::from),
            3 => fields.prop_map(|(a, b, list, present)| object(a, b, list.into(), present)),
        ]
    });
    (inside.clone(), inside.clone(), vec(inside, 0..4), 0..8_u8)
        .prop_map(|(a, b, list, present)| object(a, b, list.into(), present))
}

/// The bits of `present` say which fields there are.
fn object(a: Value, b: Value, list: Value, present: u8) -> Value {
    let fields = [("a", a), ("b", b), ("list", list)];
    let fields = fields.into_iter().enumerate();
    fields
        .filter(|(index, _)| present == 0 || present & (1 << index) != 0)
        .map(|(_, (name, value))| (name.to_owned(), value))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// Finds most of the texts and objects that a template can change, and some
/// where it is a mistake.
fn find(design: &Value) -> (Vec<String>, Vec<String>) {
    fn visit(value: &Value, place: &str, texts: &mut Vec<String>, objects: &mut Vec<String>) {
        let name = place.rsplit('/').next().unwrap_or_default();
        let is_style = name.to_lowercase().ends_with("style") || name == "page";
        match value {
            _ if is_style => {}
            Value::String(_) if name != "type" => texts.push(place.to_owned()),
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    visit(item, &format!("{place}/{index}"), texts, objects);
                }
            }
            Value::Object(fields) => {
                objects.push(place.to_owned());
                for (name, field) in fields {
                    visit(field, &format!("{place}/{name}"), texts, objects);
                }
            }
            _ => {}
        }
    }

    let (mut texts, mut objects) = (Vec::new(), Vec::new());
    visit(design, "", &mut texts, &mut objects);
    (texts, objects)
}

fn apply(edit: &Edit, design: &mut Value) {
    let (texts, objects) = find(design);
    match edit {
        Edit::Value(place, path) => {
            if !texts.is_empty() {
                let text = design.pointer_mut(place.get(&texts)).unwrap();
                *text = format!("{}{{{{{path}}}}}", text.as_str().unwrap()).into();
            }
        }
        Edit::Rule(place, name, rule) => {
            design.pointer_mut(place.get(&objects)).unwrap()[name] = rule.as_str().into();
        }
    }
}

/// Random text can have two braces in a row by chance.
fn without_places(document: &Document) -> String {
    let mut text = json::write(document).unwrap();
    while text.contains("{{") {
        text = text.replace("{{", "{ {");
    }
    text
}

/// Keeps the edits that give a usable template.
fn edited(document: &Document, edits: &[Edit]) -> (String, Template) {
    let mut design: Value = serde_json::from_str(&without_places(document)).unwrap();
    let mut template = Template::read(&design.to_string()).unwrap();
    for edit in edits {
        let mut changed = design.clone();
        apply(edit, &mut changed);
        if let Ok(accepted) = Template::read(&changed.to_string()) {
            (design, template) = (changed, accepted);
        }
    }
    (design.to_string(), template)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_template_renders_with_any_data(
        document in testing::document(),
        edits in vec(edit(), 0..30),
        data in vec(data(), 1..3),
    ) {
        let (design, template) = edited(&document, &edits);
        for data in data {
            let filled = template.fill(&data);
            prop_assert!(filled.is_ok(), "{:?} for {design} with {data}", filled.err());
            let output = render(&filled.unwrap(), &FONTS);
            prop_assert!(output.is_ok(), "{:?} for {design} with {data}", output.err());
        }
    }

    #[test]
    fn a_design_without_data_is_the_same_document(document in testing::document()) {
        let text = without_places(&document);
        let filled = Template::read(&text).unwrap().fill(&()).unwrap();
        prop_assert!(filled == json::read(&text).unwrap());
    }
}
