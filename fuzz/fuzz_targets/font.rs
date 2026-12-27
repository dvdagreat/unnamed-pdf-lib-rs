//! Broken font files give an error, and text in all others can be rendered.
#![no_main]

use libfuzzer_sys::fuzz_target;
use unnamed_pdf::{Document, FontFamily, Fonts, PageSize, Paragraph, Section, render};

const TEXT: &str = "Hello, wörld! fi 123 مرحبا नमस्ते 😀";

fuzz_target!(|bytes: &[u8]| {
    if let Ok(family) = FontFamily::new("Fuzzed", bytes.to_vec()) {
        let section = Section::new(PageSize::A6).child(Paragraph::new(TEXT));
        let document = Document::new().section(section);
        let _ = render(&document, &Fonts::new().family(family));
    }
});
