//! Any text that is read as a design can be rendered and saved again. Any
//! template can be filled.
#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use unnamed_pdf::json::Template;
use unnamed_pdf::{Fonts, bundled, json, render};

static FONTS: LazyLock<Fonts> =
    LazyLock::new(|| Fonts::new().family(bundled::inter().expect("Inter is a usable font")));

/// Has the names of the contract files and some traps.
const DATA: &str = r##"{
    "title": "{{title}}", "amount": 1.10, "zero": 0, "yes": true, "no": false, "nothing": null,
    "link": "#order-a", "customer": {"id": "a b", "name": "\u0000\n"}, "words": ["one", 2, [], {}],
    "orders": [{"id": "a", "lines": [{"text": "x"}, null, "y"]}, {"lines": {}}, {"lines": []}, 7]
}"##;

static VALUES: LazyLock<serde_json::Value> =
    LazyLock::new(|| serde_json::from_str(DATA).expect("the data is valid JSON"));

fuzz_target!(|text: &str| {
    fill(text);
    let Ok(document) = json::read(text) else {
        return;
    };
    let saved = json::write(&document).expect("a design from JSON can be saved");
    let read_again = json::read(&saved).expect("a saved design can be read");
    assert!(read_again == document, "saving changed the design");
    let _ = render(&document, &FONTS);
});

fn fill(text: &str) {
    let Ok(template) = Template::read(text) else {
        return;
    };
    let document = template.fill(&*VALUES).expect("a template can be filled");
    if !text.contains("{{") && let Ok(expected) = json::read(text) {
        assert!(document == expected, "a design without values is a document");
    }
    let _ = render(&document, &FONTS);
}
