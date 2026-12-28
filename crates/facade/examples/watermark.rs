//! A faint watermark behind the content of every page.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Container, Document, Fonts, Image, PageSize, Paragraph, Picture, Section, Watermark,
    bundled, mm, pt, render,
};

const LOGO: &[u8] = include_bytes!("../../../tests/images/rgb.png");

fn main() -> Result<(), Box<dyn Error>> {
    let logo = Picture::new(Image::new(LOGO)?).decorative().width(mm(60.0));
    let stamp = Container::column()
        .gap(mm(5.0))
        .opacity(0.12)
        .align(Align::Center)
        .child(logo)
        .child(Paragraph::new("CONFIDENTIAL").bold(true).size(pt(40.0)));

    let text = "This text is on top of the watermark and stays easy to read. ".repeat(20);
    let page = || {
        Section::new(PageSize::A5)
            .margin(mm(15.0))
            .child(Paragraph::new(text.as_str()))
    };
    let document = Document::new()
        .title("Watermark")
        .language("en")
        .watermark(Watermark::new(stamp).rotate(-30.0))
        .section(page())
        .section(page());

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/watermark.pdf",
        render(&document, &Fonts::new().family(bundled::inter()?))?.bytes,
    )?;
    Ok(())
}
