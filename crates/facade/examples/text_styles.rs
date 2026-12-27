//! Headings, font sizes, bold, italic, underline, strikethrough, color and families.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Section, Span,
    bundled, mm, pt, render,
};

const RED: Color = Color::rgb(190, 40, 40);
const GRAY: Color = Color::rgb(90, 90, 90);

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new()
        .family(bundled::inter()?)
        .family(bundled::noto_sans()?);

    let mixed = Paragraph::new("One paragraph can mix ")
        .span(Span::new("bold").bold(true))
        .span(", ")
        .span(Span::new("italic").italic(true))
        .span(", ")
        .span(Span::new("bold italic").bold(true).italic(true))
        .span(", ")
        .span(Span::new("underlined words").underline(true))
        .span(", ")
        .span(Span::new("struck out").strikethrough(true))
        .span(" and ")
        .span(Span::new("colored").color(RED).underline(true))
        .span(" text in ")
        .span(Span::new("different").size(pt(18.0)))
        .span(" sizes.");
    let noto = Paragraph::new("This paragraph uses Noto Sans with a line height of 1.6. ")
        .span("It wraps onto a second line, so the extra space between lines is easy to see.")
        .family("Noto Sans")
        .color(GRAY)
        .line_height(1.6);

    let section = Section::new(PageSize::A5)
        .margin(mm(15.0))
        .child(Heading::new("Text styles"))
        .child(space())
        .child(mixed)
        .child(space())
        .child(Heading::new("A smaller heading").level(HeadingLevel::Two))
        .child(space())
        .child(noto)
        .child(space())
        .child(
            Heading::new("Smaller again, not bold")
                .level(HeadingLevel::Three)
                .bold(false),
        )
        .child(space())
        .child(Paragraph::new("Total due: \u{20b9}1,24,500.00").bold(true));
    let document = Document::new()
        .title("Text styles")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/text_styles.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}

fn space() -> Container {
    Container::new().height(mm(5.0))
}
