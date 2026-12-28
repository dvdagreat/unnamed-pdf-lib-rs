#![allow(clippy::unwrap_used)]

use document::{Color, Component, Dimension, Document, PageSize, Paragraph, cm, inch, mm, pt, px};
use json::ReadError;

fn read_component(component: &str) -> Result<Document, ReadError> {
    json::read(&format!(
        r#"{{"version": 1, "sections": [{{"page": {{"size": "a5"}}, "children": [{component}]}}]}}"#
    ))
}

fn component(text: &str) -> Component {
    let mut document = read_component(text).unwrap();
    document.sections.remove(0).children.remove(0)
}

/// The path and message of the error.
fn error(text: &str) -> (String, String) {
    match read_component(text).unwrap_err() {
        ReadError::Invalid { path, message, .. } => (path, message),
        other => unreachable!("{other}"),
    }
}

fn assert_error(text: &str, path: &str, message: &str) {
    let (found_path, found_message) = error(text);
    assert_eq!(found_path, format!("sections[0].children[0]{path}"));
    assert!(
        found_message.contains(message),
        "`{found_message}` does not contain `{message}`"
    );
}

#[test]
fn lengths_can_have_units() {
    let width = |value: &str| {
        let text = format!(r#"{{"type": "container", "style": {{"width": {value}}}}}"#);
        component(&text).box_style().width
    };
    for (text, expected) in [
        ("12", pt(12.0)),
        ("12.5", pt(12.5)),
        ("\"12\"", pt(12.0)),
        ("\"12pt\"", pt(12.0)),
        ("\"20mm\"", mm(20.0)),
        ("\"1.5 cm\"", cm(1.5)),
        ("\"2in\"", inch(2.0)),
        ("\"16px\"", px(16.0)),
        ("\"-10px\"", px(-10.0)),
    ] {
        assert_eq!(width(text), Dimension::Length(expected), "{text}");
    }
    assert_eq!(width("\"50%\""), Dimension::Percent(50.0));
    assert_eq!(width("\"auto\""), Dimension::Auto);
}

#[test]
fn short_and_long_forms_mean_the_same() {
    let paragraph = |text: &str| component(&format!(r#"{{"type": "paragraph", {text}}}"#));
    let plain: Component = Paragraph::new("Hi").into();
    assert_eq!(paragraph(r#""text": "Hi""#), plain);
    assert_eq!(paragraph(r#""text": ["Hi"]"#), plain);
    assert_eq!(paragraph(r#""text": [{"text": "Hi"}]"#), plain);

    let table = |rows: &str| component(&format!(r#"{{"type": "table", "rows": [{rows}]}}"#));
    let long = r#"{"cells": [{"children": [{"type": "paragraph", "text": "a"}]}]}"#;
    assert_eq!(table(r#"["a"]"#), table(long));
}

#[test]
fn the_type_can_come_after_other_fields() {
    let first = component(r##"{"type": "paragraph", "text": "a", "style": {"color": "#f00"}}"##);
    let last = component(r##"{"style": {"color": "#f00"}, "text": "a", "type": "paragraph"}"##);
    assert_eq!(first, last);
    assert_eq!(
        first,
        Paragraph::new("a").color(Color::rgb(255, 0, 0)).into()
    );
}

#[test]
fn page_sizes_have_names() {
    let document = read_component(r#"{"type": "container"}"#).unwrap();
    assert_eq!(document.sections[0].page.size, PageSize::A5);
    let text = r#"{"version": 1, "sections": [{"page": {"size": "B9"}}]}"#;
    let message = json::read(text).unwrap_err().to_string();
    assert!(message.contains("`sections[0].page.size`"), "{message}");
    assert!(message.contains("expected A3, A4"), "{message}");
}

#[test]
fn errors_say_where_they_are() {
    assert_error(
        r#"{"type": "container", "children": [{"type": "paragraph", "text": "a", "style": {"width": "12 apples"}}]}"#,
        ".children[0].style.width",
        "`12 apples` is not a length such as `20mm`",
    );
    assert_error(
        r#"{"type": "container", "style": {"padding": {"top": "wide"}}}"#,
        ".style.padding.top",
        "`wide` is not a number of points or text with a unit",
    );
    assert_error(
        r#"{"type": "table", "rows": [["a", {"children": [], "colSpan": 2}]]}"#,
        ".rows[0][1].colSpan",
        "unknown field `colSpan`, expected one of `columnSpan`",
    );
    assert_error(
        r#"{"type": "container", "style": {"background": "blue"}}"#,
        ".style.background",
        "`blue` is not a color",
    );
}

#[test]
fn errors_before_the_type_say_where_they_are() {
    assert_error(
        r#"{"style": {"margin": {"left": "wide"}}, "type": "container"}"#,
        "",
        "`style.margin.left`: `wide` is not a length",
    );
    assert_error(
        r#"{"children": [{"type": "video"}], "type": "container"}"#,
        "",
        "`children[0]`: unknown variant `video`",
    );
}

#[test]
fn styles_without_an_effect_are_errors() {
    for (text, name) in [
        (
            r#"{"type": "paragraph", "text": "", "style": {"gap": 1}}"#,
            "gap",
        ),
        (
            r#"{"type": "container", "style": {"lineHeight": 1}}"#,
            "lineHeight",
        ),
        (
            r#"{"type": "image", "name": "x", "style": {"bold": true}}"#,
            "bold",
        ),
        (
            r#"{"type": "list", "items": [], "style": {"textAlign": "end"}}"#,
            "textAlign",
        ),
    ] {
        assert_error(text, ".style", &format!("`{name}` has no effect on"));
    }
}

#[test]
fn wrong_kinds_of_values_are_errors() {
    for (text, path, message) in [
        (r#"{"text": "a"}"#, "", "missing field `type`"),
        (r#"{"type": "video"}"#, "", "unknown variant `video`"),
        (r#""text""#, "", "an object with a `type`"),
        (r#"{"type": "paragraph"}"#, "", "missing field `text`"),
        (
            r#"{"type": "paragraph", "text": {"text": "a"}}"#,
            ".text",
            "expected text or a list of pieces of text",
        ),
        (
            r#"{"type": "paragraph", "text": [{"text": "a", "field": "pageNumber"}]}"#,
            ".text[0]",
            "expected exactly one of `text`, `field` and `pageOf`",
        ),
        (
            r##"{"type": "paragraph", "text": [{"text": "a", "pageOf": "#a"}]}"##,
            ".text[0]",
            "expected exactly one of `text`, `field` and `pageOf`",
        ),
        (
            r#"{"type": "paragraph", "text": [{}]}"#,
            ".text[0]",
            "expected exactly one of `text`, `field` and `pageOf`",
        ),
        (
            r#"{"type": "paragraph", "text": [{"pageOf": "chapter-2"}]}"#,
            ".text[0].pageOf",
            "`chapter-2` is not the `#id` of a component",
        ),
        (
            r#"{"type": "heading", "level": 7, "text": "a"}"#,
            ".level",
            "`7` is not a heading level, expected 1 to 6",
        ),
        (
            r#"{"type": "container", "style": {"padding": [1, 2]}}"#,
            ".style.padding",
            "expected one value for all sides or an object",
        ),
        (
            r#"{"type": "container", "style": {"width": true}}"#,
            ".style.width",
            "expected a length such as `20mm`, a percentage",
        ),
        (
            r#"{"type": "container", "style": {"background": 5}}"#,
            ".style.background",
            "expected a color",
        ),
        (
            r#"{"type": "table", "rows": [5]}"#,
            ".rows[0]",
            "expected a list of cells or an object",
        ),
        (
            r#"{"type": "container", "style": {"width": 1e300}}"#,
            ".style.width",
            "too large",
        ),
        (
            r#"{"type": "container", "style": {"shrink": 1e60}}"#,
            ".style.shrink",
            "too large",
        ),
        (
            r#"{"type": "container", "style": {"width": "3e38in"}}"#,
            ".style.width",
            "`3e38in` is not a length",
        ),
    ] {
        assert_error(text, path, message);
    }
}

#[test]
fn the_version_is_checked_before_anything_else() {
    let read = |text: &str| json::read(text).unwrap_err();
    assert_eq!(read(r#"{"sections": []}"#), ReadError::MissingVersion);
    assert_eq!(
        read(r#"{"newField": 1, "version": 2}"#),
        ReadError::UnknownVersion(2)
    );
}

#[test]
fn text_that_is_not_json_is_an_error() {
    for text in ["", "{", "[]", r#"{"version": 1, "sections": []} x"#] {
        assert!(matches!(json::read(text), Err(ReadError::Invalid { .. })));
    }
    let error = json::read("{\n  \"version\": 1,\n  oops\n}").unwrap_err();
    assert!(error.to_string().starts_with("line 3, column 3"), "{error}");
}

#[test]
fn deep_nesting_is_an_error_and_not_a_crash() {
    let open = r#"{"type": "container", "children": ["#.repeat(5000);
    let result = read_component(&(open + &"]}".repeat(5000)));
    assert!(result.unwrap_err().to_string().contains("recursion limit"));
}
