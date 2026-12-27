//! Links to the web and to other places in the document.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Fonts, Heading, HeadingLevel, Image, List, PageSize, Paragraph,
    Picture, Section, Span, TextAlign, bundled, mm, pt, render,
};

const BLUE: Color = Color::rgb(29, 78, 216);
const PHOTO: &[u8] = include_bytes!("../../../tests/images/rgb.png");

fn link(text: &str, target: &str) -> Span {
    Span::new(text).link(target).color(BLUE).underline(true)
}

fn chapter(id: &str, title: &str) -> Heading {
    Heading::new(title)
        .level(HeadingLevel::Two)
        .id(id)
        .break_before(true)
}

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);

    let contents = List::numbered([
        Paragraph::new(link("Delivery", "#delivery")),
        Paragraph::new(link("Returns", "#returns")),
    ]);
    let sentence = Paragraph::new("Questions? Write to ")
        .span(link("help@example.com", "mailto:help@example.com"))
        .span(" or read the ")
        .span(link("answers to ", "https://example.com/help"))
        .span(link("common questions", "https://example.com/help").bold(true))
        .span(" on our website, which has much more to say about every part of an order.");
    let button = Container::new()
        .link("https://example.com/track?order=2041")
        .width(mm(50.0))
        .padding(pt(8.0))
        .radius(pt(6.0))
        .background(BLUE)
        .child(
            Paragraph::new("Track your order")
                .color(Color::WHITE)
                .align(TextAlign::Center),
        );
    let photo = Picture::new(Image::new(PHOTO)?)
        .description("Test pattern")
        .width(mm(40.0))
        .link("https://example.com/photo");

    let section = Section::new(PageSize::A5)
        .margin(mm(18.0))
        .child(Heading::new("Links").id("start"))
        .child(contents)
        .child(sentence)
        .child(button)
        .child(photo)
        .child(chapter("delivery", "Delivery"))
        .child(Paragraph::new("Orders arrive within three days. ").span(link("Back", "#start")))
        .child(chapter("returns", "Returns"))
        .child(Paragraph::new("Returns are free. ").span(link("Back", "#start")))
        .footer(Paragraph::new(link("example.com", "https://example.com")));
    let document = Document::new()
        .title("Links")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/links.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
