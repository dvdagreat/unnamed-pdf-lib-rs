//! PNG and JPEG images, sizes, fitting, transparency and rounded corners.

use std::error::Error;
use std::fs;
use std::path::Path;

use unnamed_pdf::{
    Align, Color, Container, Document, Fit, Fonts, Heading, Image, PageSize, Paragraph, Picture,
    Section, bundled, mm, percent, pt, render,
};

const IMAGE_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/images");
const BLUE: Color = Color::rgb(36, 72, 130);

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let load = |name: &str| -> Result<Image, Box<dyn Error>> {
        Ok(Image::new(&fs::read(Path::new(IMAGE_FOLDER).join(name))?)?)
    };

    let mut formats = Container::row().wrap(true).gap(mm(4.0));
    for name in [
        "rgb.png",
        "rgb.jpg",
        "gray.png",
        "gray16.png",
        "gray.jpg",
        "cmyk.jpg",
        "palette.png",
        "interlaced.png",
        "profile.jpg",
        "turned-3.jpg",
        "turned-5.jpg",
        "turned-6.jpg",
        "alpha.png",
        "palette-transparent.png",
    ] {
        formats = formats.child(
            Container::column()
                .align(Align::Center)
                .child(Picture::new(load(name)?).description(format!("Test pattern from {name}")))
                .child(Paragraph::new(name).size(pt(6.0))),
        );
    }

    let mut fitting = Container::row().gap(mm(5.0));
    for (name, fit) in [
        ("Contain", Fit::Contain),
        ("Cover", Fit::Cover),
        ("Stretch", Fit::Stretch),
    ] {
        fitting = fitting.child(
            Container::new()
                .grow(1.0)
                .child(
                    Picture::new(load("rgb.jpg")?)
                        .fit(fit)
                        .width(percent(100.0))
                        .height(mm(32.0))
                        .border(pt(2.0), BLUE)
                        .radius(mm(4.0))
                        .description("Test pattern"),
                )
                .child(Paragraph::new(name)),
        );
    }

    let document = Document::new().title("Images").language("en").section(
        Section::new(PageSize::A5)
            .margin(mm(15.0))
            .background(Color::rgb(248, 246, 240))
            .child(Heading::new("Images"))
            .child(formats)
            .child(fitting.margin(mm(4.0)))
            .child(
                Picture::new(load("rgb.jpg")?)
                    .width(mm(50.0))
                    .description("Test pattern, wider"),
            ),
    );

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/images.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
