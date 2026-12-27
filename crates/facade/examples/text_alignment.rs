//! Left, center, right and justified text.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Section,
    TextAlign, TextStyle, bundled, mm, pt, render,
};

const TEXT: &str = "The invoice lists every item with its price and quantity. Taxes are shown \
    on their own line, and the total at the end is the amount to pay within thirty days.";

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let examples = [
        ("Left", TextAlign::Left),
        ("Center", TextAlign::Center),
        ("Right", TextAlign::Right),
        ("Justify", TextAlign::Justify),
    ];

    let mut section = Section::new(PageSize::A5)
        .margin(mm(15.0))
        .child(Heading::new("Text alignment"));
    for (name, align) in examples {
        section = section
            .child(Container::new().height(mm(5.0)))
            .child(Heading::new(name).level(HeadingLevel::Two).align(align))
            .child(
                Container::new()
                    .background(Color::rgb(238, 242, 248))
                    .child(Paragraph::new(TEXT).align(align)),
            );
    }
    let document = Document::new()
        .title("Text alignment")
        .language("en")
        .text_style(TextStyle {
            size: Some(pt(10.0)),
            ..TextStyle::default()
        })
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/text_alignment.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
