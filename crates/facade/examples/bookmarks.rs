//! Headings become an outline that viewers show beside the pages.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Document, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Section, bundled, mm, render,
};

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let mut section = Section::new(PageSize::A5)
        .margin(mm(18.0))
        .child(Heading::new("Handbook"));
    for chapter in 1..=3 {
        section = section.child(
            Heading::new(format!("Chapter {chapter}"))
                .level(HeadingLevel::Two)
                .break_before(chapter > 1),
        );
        for part in 1..=2 {
            section = section
                .child(Heading::new(format!("Part {chapter}.{part}")).level(HeadingLevel::Three))
                .child(Paragraph::new("Text of this part. ".repeat(20)));
        }
    }
    // `Bookmarks::None` turns the outline off.
    let document = Document::new()
        .title("Handbook")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/bookmarks.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
