#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use document::{DataProblem, DataUse, Document, PageSize};
use json::{ReadError, Template};
use serde::Serialize;
use serde_json::{Value, json};

/// A document with these components on its only page.
fn design(children: &str) -> String {
    format!(
        "{{\"version\": 1, \"sections\": [{{\"page\": {{\"size\": \"A5\"}},\n\"children\": [{children}]}}]}}"
    )
}

fn fill(children: &str, data: &impl Serialize) -> Document {
    let template = Template::read(&design(children)).unwrap();
    template.fill(data).unwrap()
}

fn paragraph(text: &str) -> String {
    json!({ "type": "paragraph", "text": text }).to_string()
}

/// The components of a filled design are the same as these.
fn assert_filled(children: &str, data: &Value, expected: &str) {
    let mut filled = fill(children, data);
    filled.data_problems.clear();
    assert_eq!(filled, json::read(&design(expected)).unwrap(), "{children}");
}

fn assert_text(text: &str, data: &impl Serialize, expected: &str) {
    let filled = fill(&paragraph(text), data);
    assert_eq!(filled.data_problems, []);
    let expected = json::read(&design(&paragraph(expected))).unwrap();
    assert_eq!(filled, expected);
}

fn data_use(name: &str, places: &[&str]) -> DataUse {
    DataUse {
        name: name.to_owned(),
        path: name.to_owned(),
        items: 0,
        places: places.iter().map(|&place| place.to_owned()).collect(),
    }
}

/// The path and message of the error in a design with these components.
fn error(children: &str) -> (String, String) {
    match Template::read(&design(children)).unwrap_err() {
        ReadError::Invalid { path, message, .. } => (path, message),
        other => unreachable!("{other}"),
    }
}

fn assert_error(children: &str, path: &str, message: &str) {
    let (found_path, found_message) = error(children);
    assert_eq!(found_path, format!("sections[0].children[0]{path}"));
    assert!(
        found_message.contains(message),
        "`{found_message}` does not contain `{message}`"
    );
}

#[test]
fn a_struct_and_a_map_work_as_data() {
    #[derive(Serialize)]
    struct Customer {
        name: &'static str,
        price: f32,
        discount: Option<f64>,
        count: u128,
    }

    let customer = Customer {
        name: "Asha",
        price: 0.1,
        discount: None,
        count: u128::MAX,
    };
    assert_text(
        "{{name}} {{price}} {{discount}}{{count}}",
        &customer,
        "Asha 0.1 340282366920938463463374607431768211455",
    );
    let map = BTreeMap::from([("naïve-key", vec!["a", "b"])]);
    assert_text("{{naïve-key.1}}", &map, "b");
}

#[test]
fn numbers_stay_as_the_json_has_them() {
    let data: Value = serde_json::from_str("[1.0, -5, 1e21, 0.30000000000000004]").unwrap();
    let written = serde_json::to_string(&data).unwrap();
    let expected = written.trim_matches(['[', ']']).replace(',', " ");
    assert_text("{{0}} {{1}} {{2}} {{3}}", &data, &expected);
}

#[test]
fn data_is_never_read_as_a_template() {
    let data = json!({ "name": "{{other}} {{", "other": "secret" });
    assert_text("{{name}}", &data, "{{other}} {{");
}

#[test]
fn a_template_can_be_filled_again() {
    let template = Template::read(&design(&paragraph("{{name}}"))).unwrap();
    let fill = |name: &str| template.fill(&json!({ "name": name })).unwrap();
    let first = fill("a");
    assert_ne!(first, fill("b"));
    assert_eq!(first, fill("a"));
}

#[test]
fn a_missing_value_is_blank_and_reported_once() {
    let both = format!(
        "{}, {}",
        paragraph("{{a.b}} and {{a.b}}"),
        r#"{"type": "heading", "text": "{{a.b}}", "id": "{{a.c}}"}"#
    );
    let filled = fill(&both, &json!({ "a": {} }));
    let (text, title) = (
        "sections[0].children[0].text",
        "sections[0].children[1].text",
    );
    assert_eq!(
        filled.data_problems,
        [
            DataProblem::Missing(data_use("a.b", &[text, title])),
            DataProblem::Missing(data_use("a.c", &["sections[0].children[1].id"])),
        ]
    );
    assert_filled(
        &both,
        &json!({}),
        r#"{"type": "paragraph", "text": " and "}, {"type": "heading", "text": ""}"#,
    );
}

#[test]
fn null_is_blank_on_purpose() {
    for data in [
        json!({ "customer": { "name": null } }),
        json!({ "customer": null }),
    ] {
        assert_text("{{customer.name}}", &data, "");
    }
}

#[test]
fn lists_and_objects_are_not_text() {
    for data in [json!({ "a": [] }), json!({ "a": { "b": 1 } })] {
        let filled = fill(&paragraph("{{a}}"), &data);
        let expected = data_use("a", &["sections[0].children[0].text"]);
        assert_eq!(filled.data_problems, [DataProblem::NotText(expected)]);
    }
}

#[test]
fn text_has_no_names_and_lists_have_only_numbers() {
    let data = json!({ "text": "a", "list": ["a"] });
    for path in ["text.name", "list.name", "list.1", "list.+0", "list.-1"] {
        let template = Template::read(&design(&paragraph(&format!("{{{{{path}}}}}"))));
        let Ok(template) = template else {
            assert_eq!(path, "list.+0");
            continue;
        };
        let problems = template.fill(&data).unwrap().data_problems;
        assert!(matches!(problems[..], [DataProblem::Missing(_)]), "{path}");
    }
}

#[test]
fn conditions_look_at_whether_a_value_exists() {
    let shown = json!({ "a": 0, "b": "x", "c": true, "d": [0], "e": { "f": null } });
    let hidden = json!({ "a": null, "b": "", "c": false, "d": [], "e": {} });
    for name in ["a", "b", "c", "d", "e"] {
        let show_if = format!(r#"{{"type": "divider", "showIf": "{name}"}}"#);
        let show_unless = format!(r#"{{"type": "divider", "showUnless": "{name}"}}"#);
        let divider = r#"{"type": "divider"}"#;
        assert_filled(&show_if, &shown, divider);
        assert_filled(&show_if, &hidden, "");
        assert_filled(&show_unless, &shown, "");
        assert_filled(&show_unless, &hidden, divider);
    }
    assert_eq!(
        fill(r#"{"type": "divider", "showIf": "x.y"}"#, &json!({})).data_problems,
        []
    );
}

#[test]
fn inner_items_can_use_outer_ones() {
    let repeated = r#"{"type": "container", "repeat": "a in list", "children": [
        {"type": "paragraph", "repeat": "b in a.list", "text": "{{name}} {{a.name}} {{b}}"}
    ]}"#;
    let data = json!({
        "name": "all",
        "a": "hidden by the name of the item",
        "list": [{ "name": "1", "list": ["x", "y"] }, { "name": "2", "list": null }],
    });
    let expected = r#"{"type": "container", "children": [
        {"type": "paragraph", "text": "all 1 x"}, {"type": "paragraph", "text": "all 1 y"}
    ]}, {"type": "container"}"#;
    assert_filled(repeated, &data, expected);
    assert_eq!(fill(repeated, &data).data_problems, []);
}

#[test]
fn what_items_lack_is_reported_once() {
    let repeated = r#"{"type": "paragraph", "repeat": "item in a.items", "text": "{{item.name}}"},
        {"type": "paragraph", "repeat": "item in a.items", "text": "{{item.name}}"},
        {"type": "paragraph", "repeat": "item in other", "text": "{{item.name}}"}"#;
    let items: Vec<Value> = (0..1000)
        .map(|index| match index % 2 {
            0 => json!({ "name": "x" }),
            _ => json!({}),
        })
        .collect();
    let filled = fill(repeated, &json!({ "a": { "items": items }, "other": [1] }));
    let place = |index| format!("sections[0].children[{index}].text");
    assert_eq!(
        filled.data_problems,
        [
            DataProblem::Missing(DataUse {
                name: "item.name".to_owned(),
                path: "a.items.1.name".to_owned(),
                items: 500,
                places: vec![place(0), place(1)],
            }),
            DataProblem::Missing(DataUse {
                name: "item.name".to_owned(),
                path: "other.0.name".to_owned(),
                items: 1,
                places: vec![place(2)],
            }),
        ]
    );
    assert_eq!(
        filled.data_problems[0].to_string(),
        "the data has no value for `item.name` in 500 items, first at `a.items.1.name`, used at \
         `sections[0].children[0].text` and one other place"
    );
}

#[test]
fn a_list_that_cannot_be_repeated_gives_nothing() {
    let repeated = r#"{"type": "divider", "repeat": "item in items"}"#;
    let place = data_use("items", &["sections[0].children[0]"]);
    let problems = |data: Value| {
        assert_filled(repeated, &data, "");
        fill(repeated, &data).data_problems
    };
    assert_eq!(problems(json!({ "items": [] })), []);
    assert_eq!(problems(json!({ "items": null })), []);
    assert_eq!(problems(json!({})), [DataProblem::Missing(place.clone())]);
    for other in [json!("a"), json!({ "0": 1 }), json!(1)] {
        let problems = problems(json!({ "items": other }));
        assert_eq!(problems, [DataProblem::NotList(place.clone())]);
    }
}

#[test]
fn a_hidden_list_is_not_missed() {
    let repeated = r#"{"type": "divider", "repeat": "item in order.items", "showIf": "order"}"#;
    assert_eq!(fill(repeated, &json!({})).data_problems, []);
    let reported = fill(repeated, &json!({ "order": 1 })).data_problems;
    assert!(matches!(reported[..], [DataProblem::Missing(_)]));
}

#[test]
fn a_contents_page_can_be_repeated_over_the_chapters() {
    let entry = json!({
        "type": "paragraph",
        "repeat": "chapter in chapters",
        "text": ["{{chapter.title}} ", { "pageOf": "#chapter-{{chapter.id}}" }],
    });
    let data =
        json!({ "chapters": [{ "id": 1, "title": "Sales" }, { "id": 2, "title": "Costs" }] });
    let expected = [("Sales ", "#chapter-1"), ("Costs ", "#chapter-2")].map(|(title, id)| {
        json!({ "type": "paragraph", "text": [title, { "pageOf": id }] }).to_string()
    });
    assert_filled(&entry.to_string(), &data, &expected.join(","));
}

#[test]
fn a_page_reference_works_with_any_data() {
    let reference =
        |id: &str| json!({ "type": "paragraph", "text": [{ "pageOf": id }] }).to_string();
    for (data, expected) in [
        (json!({ "id": "a" }), "#a"),
        (json!({ "id": 7 }), "#7"),
        (json!({ "id": "" }), "#"),
        (json!({ "id": null }), "#"),
        (json!({ "id": [1] }), "#"),
        (json!({}), "#"),
    ] {
        assert_filled(&reference("#{{id}}"), &data, &reference(expected));
    }
    assert_error(
        &reference("{{id}}"),
        ".text[0].pageOf",
        "has to start with `#`",
    );
}

#[test]
fn a_document_without_sections_gets_an_empty_page() {
    let text = r##"{"version": 1, "sections": [
        {"page": {"size": "A6", "background": "#ff0000"}, "showIf": "a", "footer": {"type": "divider"}, "children": [{"type": "divider"}]},
        {"page": {"size": "A5"}, "repeat": "b in list"}
    ]}"##;
    let filled = Template::read(text).unwrap().fill(&json!({ "list": [] }));
    let filled = filled.unwrap();
    assert_eq!(filled.data_problems, [DataProblem::NoSections]);
    let [section] = filled.sections.as_slice() else {
        unreachable!("there is one section");
    };
    assert_eq!(section.page.size, PageSize::A6);
    assert!(section.page.background.is_some());
    assert!(section.children.is_empty() && section.footer.is_none());
}

#[test]
fn a_design_without_data_is_a_document() {
    for text in [
        include_str!("contract/every-field.json"),
        include_str!("contract/defaults-written-out.json"),
        include_str!("contract/short-forms.json"),
        include_str!("contract/long-forms.json"),
        include_str!("../../facade/examples/invoice.json"),
        r#"{"version": 1, "sections": []}"#,
    ] {
        let filled = Template::read(text).unwrap().fill(&()).unwrap();
        assert_eq!(filled, json::read(text).unwrap());
    }
}

#[test]
fn braces_in_a_document_are_text() {
    let document = json::read(&design(&paragraph("{{name}} {{"))).unwrap();
    assert!(json::write(&document).unwrap().contains("{{name}} {{"));
}

#[test]
fn broken_values_say_where_they_are() {
    for text in ["{{", "{{}}", "{{a..b}}", "Dear {{name"] {
        let (path, _) = error(&paragraph(text));
        assert_eq!(path, "sections[0].children[0].text");
    }
    assert_error(
        r#"{"type": "table", "rows": [["a", "{{a b}}"]]}"#,
        ".rows[0][1]",
        "`a b` is not the name of a value, expected a form such as `customer.name`",
    );
    let message = Template::read(&design(&paragraph("{{"))).unwrap_err();
    let expected = "line 2, column 25, at `sections[0].children[0].text`: ";
    assert!(message.to_string().starts_with(expected), "{message}");
}

#[test]
fn only_content_can_have_values() {
    for (component, path) in [
        (
            r#"{"type": "divider", "style": {"width": "{{a}}"}}"#,
            ".style.width",
        ),
        (
            r#"{"type": "divider", "style": {"background": "{{a}}"}}"#,
            ".style.background",
        ),
        (
            r#"{"type": "container", "style": {"fontFamily": "{{a}}"}}"#,
            ".style.fontFamily",
        ),
        (r#"{"type": "{{a}}"}"#, ".type"),
        (r#"{"type": "divider", "pattern": "{{a}}"}"#, ".pattern"),
        (
            r#"{"type": "list", "items": [], "marker": {"text": "{{a}}"}}"#,
            ".marker.text",
        ),
        (r#""{{a}}""#, ""),
    ] {
        assert_error(component, path, "is not possible here");
    }
}

#[test]
fn wrong_rules_say_where_they_are() {
    let divider = |rule: &str, text: &str| format!(r#"{{"type": "divider", "{rule}": "{text}"}}"#);
    for text in [
        "items",
        "item in",
        "in items",
        "a.b in c",
        "a in b c",
        "a in b..c",
        "",
    ] {
        assert_error(
            &divider("repeat", text),
            ".repeat",
            "expected a form such as `item in items`",
        );
    }
    for rule in ["showIf", "showUnless"] {
        for text in ["", "a..b", "{{a}}", "a > 1"] {
            assert_error(&divider(rule, text), &format!(".{rule}"), "is not the name");
        }
    }
    assert_error(
        r#"{"type": "divider", "showIf": "a", "showIf": "b"}"#,
        ".showIf",
        "duplicate field `showIf`",
    );
    assert_error(
        r#"{"type": "divider", "style": {"showIf": "a"}}"#,
        ".style.showIf",
        "unknown field `showIf`",
    );
    assert_error(
        r#"{"type": "table", "rows": [[{"children": [], "showIf": "a"}]]}"#,
        ".rows[0][0].showIf",
        "unknown field `showIf`",
    );
}

#[test]
fn a_header_cannot_be_repeated() {
    let text = r#"{"version": 1, "sections": [{"page": {"size": "A5"}, "header": {"type": "divider", "repeat": "a in b"}}]}"#;
    let message = Template::read(text).unwrap_err().to_string();
    assert!(message.contains("`sections[0].header.repeat`"), "{message}");
    assert!(message.contains("only something in a list"), "{message}");
}

#[test]
fn a_name_cannot_be_used_twice() {
    let inner = r#"{"type": "divider", "repeat": "item in item.parts"}"#;
    assert_error(
        &format!(r#"{{"type": "container", "children": [{inner}], "repeat": "item in items"}}"#),
        "",
        "`sections[0].children[0].children[0]` is repeated inside of this and also names",
    );
    let next_to_each_other = format!("{inner}, {inner}");
    assert!(Template::read(&design(&next_to_each_other)).is_ok());
}

#[test]
fn other_mistakes_have_the_same_place_as_in_a_document() {
    for component in [
        r#"{"type": "container", "style": {"padding": {"top": "wide"}}}"#,
        r#"{"type": "table", "rows": [["a", {"children": [], "colSpan": 2}]]}"#,
        r#"{"type": "heading", "level": 9, "text": "a"}"#,
        r#"{"type": "heading"}"#,
        r#"{"type": "video"}"#,
        r#"{"type": "paragraph", "text": "a", "text": "b"}"#,
        r#"{"type": "paragraph", "text": [{"link": "a"}]}"#,
        r#"{"type": "paragraph" "text": "a"}"#,
        r#"{"type": "divider"}, "#,
    ] {
        let design = design(component);
        let place = |error| match error {
            ReadError::Invalid { path, line, .. } => (path, line),
            other => unreachable!("{other}"),
        };
        let expected = place(json::read(&design).unwrap_err());
        let found = place(Template::read(&design).unwrap_err());
        assert_eq!(found, expected, "{component}");
    }
    let without_type = r#"{"children": [{"type": "video"}], "type": "container"}"#;
    assert_error(without_type, ".children[0]", "unknown variant `video`");
}

#[test]
fn a_template_needs_a_known_version() {
    assert_eq!(Template::read("{}"), Err(ReadError::MissingVersion));
    let error = Template::read(r#"{"version": 2}"#);
    assert_eq!(error, Err(ReadError::UnknownVersion(2)));
    let message = Template::read("{\"version\": 1\n}")
        .unwrap_err()
        .to_string();
    assert!(message.starts_with("line 2, column 1:"), "{message}");
}

#[test]
fn a_document_with_rules_is_a_template() {
    for rule in [
        r#""showIf": "a""#,
        r#""showUnless": "a""#,
        r#""repeat": "a in b""#,
    ] {
        for component in [
            format!(r#"{{"type": "divider", {rule}}}"#),
            format!(r#"{{{rule}, "type": "divider"}}"#),
        ] {
            let message = json::read(&design(&component)).unwrap_err().to_string();
            assert!(
                message.contains("works only in a template, use `Template::read`"),
                "{message}"
            );
            assert!(message.contains("`sections[0].children[0]"), "{message}");
        }
    }
}

#[test]
fn data_that_is_not_json_is_an_error() {
    let template = Template::read(&design("")).unwrap();
    let error = template.fill(&BTreeMap::from([((1, 2), 3)])).unwrap_err();
    assert!(error.to_string().starts_with("the data cannot be used: "));
}
