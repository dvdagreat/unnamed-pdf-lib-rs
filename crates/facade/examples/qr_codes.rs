//! QR codes that phones can read.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Color, Container, Document, ErrorCorrection, Fonts, Heading, PageSize, Paragraph,
    Picture, Section, bundled, mm, render,
};

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let payment = Container::row()
        .align(Align::Center)
        .gap(mm(4.0))
        .child(Picture::qr_code("https://example.com/pay/2041").width(mm(35.0)))
        .child(Paragraph::new("Scan to pay invoice 2041").grow(1.0));
    let colored = Picture::qr_code("नमस्ते, こんにちは, hello 👋")
        .correction(ErrorCorrection::High)
        .color(Color::rgb(30, 58, 138))
        .description("QR code with a greeting")
        .width(mm(45.0));
    let long = Picture::qr_code("A long text needs more squares. ".repeat(12)).width(mm(60.0));

    let section = Section::new(PageSize::A5)
        .margin(mm(18.0))
        .child(Heading::new("QR codes"))
        .child(payment)
        .child(colored)
        .child(long);
    let document = Document::new()
        .title("QR codes")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/qr_codes.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
