//! Broken image files give an error, and all others can be used.
#![no_main]

use libfuzzer_sys::fuzz_target;
use unnamed_pdf::{Document, Fonts, Image, PageSize, Picture, Section, render};

fuzz_target!(|bytes: &[u8]| {
    if let Ok(image) = Image::new(bytes) {
        let section = Section::new(PageSize::A6).child(Picture::new(image));
        let document = Document::new().section(section);
        render(&document, &Fonts::new()).expect("a valid image can be used");
    }
});
