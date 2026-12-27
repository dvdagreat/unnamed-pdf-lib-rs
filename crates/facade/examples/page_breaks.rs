//! Content that continues over several pages, and ways to control where it breaks.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Section,
    TextAlign, bundled, mm, pt, render,
};

const BLUE: Color = Color::rgb(36, 99, 180);
const PALE: Color = Color::rgb(235, 242, 250);
const TEXT: &str = "Long text continues on the next page. A page never ends or starts with a \
    single line of a longer paragraph, because such lines are hard to follow. The box around \
    this text stays open where the page ends and is closed after the last line. ";

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);

    let boxed = Container::new()
        .padding(mm(5.0))
        .border(pt(2.0), BLUE)
        .radius(mm(4.0))
        .background(PALE)
        .child(Paragraph::new(TEXT.repeat(9)).align(TextAlign::Justify));
    let whole = Container::new()
        .margin(mm(4.0))
        .padding(mm(5.0))
        .background(PALE)
        .keep_together(true)
        .child(Heading::new("Kept together").level(HeadingLevel::Two))
        .child(Paragraph::new(TEXT));

    let mut section = Section::new(PageSize::A6)
        .margin(mm(10.0))
        .child(Heading::new("Page breaks"))
        .child(boxed);
    for _ in 0..4 {
        section = section.child(whole.clone());
    }
    let section = section.child(
        Heading::new("A new page")
            .level(HeadingLevel::Two)
            .break_before(true),
    );
    let document = Document::new()
        .title("Page breaks")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/page_breaks.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
