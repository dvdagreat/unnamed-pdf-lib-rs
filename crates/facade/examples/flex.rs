//! Rows, columns, gaps, growth and absolute positions.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Color, Container, Document, Edges, Fonts, Heading, HeadingLevel, Justify, PageSize,
    Paragraph, Position, Section, bundled, mm, percent, pt, render,
};

const BLUE: Color = Color::rgb(36, 99, 180);
const PALE: Color = Color::rgb(225, 236, 248);
const RED: Color = Color::rgb(200, 60, 50);

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);

    let spread = Container::row()
        .justify(Justify::SpaceBetween)
        .align(Align::Center)
        .child(tile("Start"))
        .child(tile("Tall").padding(mm(6.0)))
        .child(tile("End"));
    let growing = Container::row()
        .gap(mm(3.0))
        .child(tile("Fixed").width(mm(30.0)))
        .child(tile("Takes 1 part").grow(1.0).basis(mm(0.0)))
        .child(tile("Takes 2 parts").grow(2.0).basis(mm(0.0)));
    let wrapping = (1..=7).fold(Container::row().wrap(true).gap(mm(3.0)), |row, number| {
        row.child(tile(&format!("Item {number}")).width(percent(30.0)))
    });
    let card = tile("A card with a label in its corner")
        .position(Position::Relative)
        .padding(mm(8.0))
        .child(
            Paragraph::new("NEW")
                .color(Color::WHITE)
                .size(pt(8.0))
                .background(RED)
                .padding(Edges::symmetric(pt(2.0), pt(5.0)))
                .position(Position::Absolute)
                .top(mm(0.0))
                .right(mm(0.0)),
        );

    let document = Document::new().title("Flex layout").language("en").section(
        Section::new(PageSize::A5)
            .margin(mm(15.0))
            .child(Heading::new("Flex layout"))
            .child(title("Space between"))
            .child(spread)
            .child(title("Growth"))
            .child(growing)
            .child(title("Wrapping"))
            .child(wrapping)
            .child(title("Absolute position"))
            .child(card),
    );

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/flex.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}

fn title(text: &str) -> Heading {
    Heading::new(text)
        .level(HeadingLevel::Two)
        .margin(Edges::new(mm(6.0), mm(0.0), mm(2.0), mm(0.0)))
}

fn tile(text: &str) -> Container {
    Container::new()
        .padding(mm(3.0))
        .background(PALE)
        .border(pt(1.0), BLUE)
        .radius(mm(1.5))
        .child(Paragraph::new(text))
}
