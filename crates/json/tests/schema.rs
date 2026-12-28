#![cfg(feature = "schema")]
#![allow(clippy::unwrap_used)]

/// Run with `UPDATE_SCHEMA=1` to write the file after a change of the format.
#[test]
fn the_published_schema_is_current() {
    let schema = json::generate_schema();
    assert_current("document-v1.schema.json", &schema, json::SCHEMA);
}

/// `UPDATE_SCHEMA=1` works here too.
#[test]
fn the_published_schema_of_templates_is_current() {
    let schema = json::generate_template_schema();
    assert_current("template-v1.schema.json", &schema, json::TEMPLATE_SCHEMA);
}

fn assert_current(file: &str, schema: &str, published: &str) {
    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/schema/");
        std::fs::write(format!("{directory}{file}"), schema).unwrap();
        return;
    }
    assert!(
        schema == published,
        "the format changed, see the comment of this test"
    );
}
