//! Headings of all six levels, and one with its own look.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Document, Edges, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Section, bundled,
    mm, pt, render,
};

const LEVELS: [(HeadingLevel, &str); 6] = [
    (HeadingLevel::One, "The title of the document"),
    (HeadingLevel::Two, "A chapter"),
    (HeadingLevel::Three, "A section"),
    (HeadingLevel::Four, "A part of a section"),
    (HeadingLevel::Five, "A smaller part"),
    (HeadingLevel::Six, "The smallest part"),
];

const SPACE_ABOVE: Edges = Edges::new(mm(6.0), mm(0.0), mm(1.0), mm(0.0));

fn main() -> Result<(), Box<dyn Error>> {
    let page = Section::new(PageSize::A5).margin(mm(15.0));
    let page = LEVELS.into_iter().fold(page, |page, (level, text)| {
        page.child(Heading::new(text).level(level).margin(SPACE_ABOVE))
            .child(Paragraph::new(
                "Text below the heading stays on the same page.",
            ))
    });
    let own_look = Heading::new("A heading with its own look")
        .level(HeadingLevel::Two)
        .margin(SPACE_ABOVE)
        .size(pt(20.0))
        .bold(false)
        .italic(true)
        .color(Color::rgb(190, 24, 93));

    let document = Document::new()
        .title("Headings")
        .language("en")
        .section(page.child(own_look));

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/headings.pdf",
        render(&document, &Fonts::new().family(bundled::inter()?))?.bytes,
    )?;
    Ok(())
}
