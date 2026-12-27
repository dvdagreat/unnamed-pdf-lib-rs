#![cfg(feature = "schema")]
#![allow(clippy::unwrap_used)]

/// Run with `UPDATE_SCHEMA=1` to write the file after a change of the format.
#[test]
fn the_published_schema_is_current() {
    let schema = json::generate_schema();
    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/schema/document-v1.schema.json"
        );
        std::fs::write(path, &schema).unwrap();
        return;
    }
    assert!(
        schema == json::SCHEMA,
        "the format changed, see the comment of this test"
    );
}
