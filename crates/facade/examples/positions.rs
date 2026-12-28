//! Relative and absolute positions, as in CSS.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Edges, Fonts, PageSize, Paragraph, Position, Section, bundled, mm,
    percent, pt, render,
};

const GRAY: Color = Color::rgb(243, 244, 246);
const BLUE: Color = Color::rgb(37, 99, 235);

fn label(text: &str) -> Container {
    Container::new()
        .padding(mm(2.0))
        .background(BLUE)
        .child(Paragraph::new(text).color(Color::WHITE).size(pt(8.0)))
}

fn main() -> Result<(), Box<dyn Error>> {
    // Absolute components are placed inside the nearest one that is relative.
    let corner = |text| label(text).position(Position::Absolute);
    let card = Container::new()
        .position(Position::Relative)
        .height(mm(50.0))
        .background(GRAY)
        .child(corner("top left").top(mm(3.0)).left(mm(3.0)))
        .child(corner("top right").top(mm(3.0)).right(mm(3.0)))
        .child(
            corner("bottom, half as wide")
                .bottom(mm(3.0))
                .left(mm(3.0))
                .width(percent(50.0)),
        );

    let gap = Edges::new(mm(6.0), mm(0.0), mm(0.0), mm(0.0));
    let moved = label("relative: moved, but its place stays reserved")
        .position(Position::Relative)
        .left(mm(12.0))
        .top(mm(3.0))
        .width(percent(80.0))
        .margin(gap);
    let page = Section::new(PageSize::A6)
        .margin(mm(12.0))
        .child(card)
        .child(moved)
        .child(label("static: in the normal flow").margin(gap));
    let document = Document::new()
        .title("Positions")
        .language("en")
        .section(page);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/positions.pdf",
        render(&document, &Fonts::new().family(bundled::inter()?))?.bytes,
    )?;
    Ok(())
}
