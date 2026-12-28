//! Compares every object of some PDF files with saved text files.
//!
//! After a change that is meant to change a file, write the text again and read
//! the difference: `UPDATE_GOLDEN=1 cargo test -p unnamed-pdf --test golden`
#![allow(clippy::unwrap_used)]

use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

use lopdf::{Dictionary, Object, Stream};
use unnamed_pdf::{FontFamily, Fonts, Image, bundled, json, render};

fn test_file(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    fs::read(folder.join(name)).unwrap()
}

fn fonts() -> Fonts {
    let family = |name: &str, file: &str| {
        FontFamily::new(name, test_file(&format!("fonts/{file}"))).unwrap()
    };
    Fonts::new()
        .family(bundled::inter().unwrap())
        .family(family("Inter CFF", "Inter-CFF-Subset.otf"))
        .family(family("Arabic", "NotoSansArabic-Regular.ttf"))
        .family(family("Devanagari", "NotoSansDevanagari-Regular.ttf"))
        .emoji(bundled::emoji().unwrap())
}

const IMAGES: [(&str, &str); 12] = [
    ("alpha", "alpha.png"),
    ("photo", "rgb.jpg"),
    ("turned", "turned-5.jpg"),
    ("turned-3", "turned-3.jpg"),
    ("turned-6", "turned-6.jpg"),
    ("palette", "palette.png"),
    ("gray16", "gray16.png"),
    ("profile", "profile.jpg"),
    ("cmyk", "cmyk.jpg"),
    ("shapes", "shapes.svg"),
    ("check", "check.svg"),
    ("fade", "fade.svg"),
];

fn check(name: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let design = fs::read_to_string(folder.join(format!("{name}.json"))).unwrap();
    let document = IMAGES
        .iter()
        .fold(json::read(&design).unwrap(), |document, (name, file)| {
            let image = Image::new(&test_file(&format!("images/{file}"))).unwrap();
            document.image(*name, image)
        });
    let output = render(&document, &fonts()).unwrap();
    assert_eq!(output.problems, []);

    let found = describe(&lopdf::Document::load_mem(&output.bytes).unwrap());
    let saved_path = folder.join(format!("{name}.txt"));
    if env::var_os("UPDATE_GOLDEN").is_some() {
        fs::write(&saved_path, &found).unwrap();
    }
    let saved = fs::read_to_string(saved_path).unwrap();
    for (number, (found, saved)) in (1..).zip(found.lines().zip(saved.lines())) {
        assert_eq!(found, saved, "line {number} of {name}.txt");
    }
    assert_eq!(found, saved, "{name}.txt has another number of lines");
}

#[test]
fn boxes() {
    check("boxes");
}

#[test]
fn emoji() {
    check("emoji");
}

#[test]
fn pictures() {
    check("pictures");
}

#[test]
fn structure() {
    check("structure");
}

#[test]
fn text() {
    check("text");
}

fn describe(file: &lopdf::Document) -> String {
    let mut text = String::new();
    for ((number, _), object) in &file.objects {
        match object {
            Object::Stream(stream) if is_container(stream) => {}
            Object::Stream(stream) => {
                writeln!(text, "{number}: {}", show_dictionary(&stream.dict)).unwrap();
                text.push_str(&show_content(stream));
            }
            other => writeln!(text, "{number}: {}", show(other)).unwrap(),
        }
    }
    text
}

/// These hold other objects, which are listed by themselves.
fn is_container(stream: &Stream) -> bool {
    let kind = stream.dict.get(b"Type").and_then(Object::as_name);
    kind.is_ok_and(|kind| [&b"ObjStm"[..], b"XRef"].contains(&kind))
}

/// Text line by line. Fonts, pixels and color profiles have only their size.
fn show_content(stream: &Stream) -> String {
    let content = match stream.decompressed_content() {
        Ok(content) => content,
        Err(_) => stream.content.clone(),
    };
    let is_binary = content.contains(&0) || stream.dict.has(b"ColorSpace");
    if is_binary {
        return format!("  {} bytes\n", content.len());
    }
    let mut lines = String::new();
    for line in content.split(|&byte| byte == b'\n') {
        writeln!(lines, "  {}", line.escape_ascii()).unwrap();
    }
    lines
}

fn show(object: &Object) -> String {
    match object {
        Object::Null => "null".to_owned(),
        Object::Boolean(value) => value.to_string(),
        Object::Integer(value) => value.to_string(),
        Object::Real(value) => value.to_string(),
        Object::Name(name) => format!("/{}", name.escape_ascii()),
        Object::String(text, _) => format!("({})", text.escape_ascii()),
        Object::Reference((number, _)) => format!("{number} R"),
        Object::Array(items) => {
            let items: Vec<String> = items.iter().map(show).collect();
            format!("[{}]", items.join(" "))
        }
        Object::Dictionary(dictionary) => show_dictionary(dictionary),
        Object::Stream(stream) => show_dictionary(&stream.dict),
    }
}

fn show_dictionary(dictionary: &Dictionary) -> String {
    let entries: Vec<String> = dictionary
        .iter()
        .filter(|(key, _)| *key != b"Length")
        .map(|(key, value)| format!("/{} {}", key.escape_ascii(), show(value)))
        .collect();
    format!("<<{}>>", entries.join(" "))
}
