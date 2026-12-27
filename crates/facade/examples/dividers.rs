//! Lines between content.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Divider, Document, Edges, Fonts, Heading, LinePattern, PageSize, Paragraph,
    Section, bundled, mm, pt, render,
};

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);
    let around = Edges::symmetric(pt(10.0), pt(0.0));
    let blue = Color::rgb(29, 78, 216);

    let columns = ["Orders\n1,204", "Returns\n12", "Rating\n4.8"];
    let mut row = Container::row().gap(mm(8.0));
    for (index, text) in columns.into_iter().enumerate() {
        if index > 0 {
            row = row.child(Divider::vertical());
        }
        row = row.child(Paragraph::new(text).grow(1.0));
    }

    let section = Section::new(PageSize::A5)
        .margin(mm(18.0))
        .child(Heading::new("Dividers"))
        .child(Paragraph::new("A thin gray line"))
        .child(Divider::new().margin(around))
        .child(Paragraph::new("Thicker and in color"))
        .child(Divider::new().thickness(pt(3.0)).color(blue).margin(around))
        .child(Paragraph::new("Dashed"))
        .child(
            Divider::new()
                .pattern(LinePattern::Dashed)
                .color(blue)
                .margin(around),
        )
        .child(Paragraph::new("Dotted and half transparent"))
        .child(
            Divider::new()
                .pattern(LinePattern::Dotted)
                .thickness(pt(4.0))
                .color(blue.with_alpha(128))
                .margin(around),
        )
        .child(Paragraph::new("Vertical lines in a row"))
        .child(row.margin(around));
    let document = Document::new()
        .title("Dividers")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/dividers.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
