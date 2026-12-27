//! Icons and drawings from SVG files. Needs the feature `svg`.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Color, Container, Document, Fonts, Heading, Image, PageSize, Paragraph, Picture,
    Section, bundled, mm, pt, render,
};

const CHECK: &[u8] = include_bytes!("../../../tests/images/check.svg");
const SHAPES: &[u8] = include_bytes!("../../../tests/images/shapes.svg");

fn step(icon: &Image, text: &str, color: Color) -> Container {
    Container::row()
        .gap(pt(8.0))
        .align(Align::Center)
        .child(Picture::icon(icon.clone(), pt(18.0)).color(color))
        .child(Paragraph::new(text))
}

fn main() -> Result<(), Box<dyn Error>> {
    let check = Image::new(CHECK)?;
    let shapes = Image::new(SHAPES)?;
    let fonts = Fonts::new().family(bundled::inter()?);

    let section = Section::new(PageSize::A4)
        .margin(mm(20.0))
        .child(Heading::new("Icons"))
        .child(step(&check, "Order received", Color::rgb(22, 163, 74)))
        .child(step(&check, "Payment confirmed", Color::rgb(37, 99, 235)))
        .child(step(
            &check,
            "Without a color, an icon has the one of the text",
            Color::BLACK,
        ))
        .child(Picture::icon(check, mm(40.0)).color(Color::rgb(219, 39, 119)))
        .child(
            Picture::new(shapes)
                .description("Gradients, masks and transparent shapes")
                .width(mm(150.0)),
        );
    let document = Document::new()
        .title("Icons")
        .language("en")
        .section(section);

    let output = render(&document, &fonts)?;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/examples-output");
    fs::create_dir_all(folder)?;
    fs::write(format!("{folder}/icons.pdf"), output.bytes)?;
    Ok(())
}
