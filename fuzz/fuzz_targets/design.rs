//! Any text that is read as a design can be rendered and saved again.
#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use unnamed_pdf::{Fonts, bundled, json, render};

static FONTS: LazyLock<Fonts> =
    LazyLock::new(|| Fonts::new().family(bundled::inter().expect("Inter is a usable font")));

fuzz_target!(|text: &str| {
    let Ok(document) = json::read(text) else {
        return;
    };
    let saved = json::write(&document).expect("a design from JSON can be saved");
    let read_again = json::read(&saved).expect("a saved design can be read");
    assert!(read_again == document, "saving changed the design");
    let _ = render(&document, &FONTS);
});
