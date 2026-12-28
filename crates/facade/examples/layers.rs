//! Layers below and above the content. Each has the whole page for itself.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Edges, Fonts, Layer, PageSize, Paragraph, Position, Section,
    bundled, mm, pt, render,
};

const YELLOW: Color = Color::rgb(254, 240, 138);
const RED: Color = Color::rgb(185, 28, 28);

fn main() -> Result<(), Box<dyn Error>> {
    let marker = Container::new()
        .margin(Edges::new(mm(5.0), mm(20.0), mm(0.0), mm(0.0)))
        .height(mm(14.0))
        .background(YELLOW);
    let stamp = Container::new()
        .position(Position::Absolute)
        .top(mm(20.0))
        .right(mm(5.0))
        .padding(mm(3.0))
        .radius(mm(2.0))
        .border(pt(2.0), RED)
        .child(Paragraph::new("PAID").bold(true).color(RED).size(pt(18.0)));

    let page = Section::new(PageSize::A6)
        .margin(mm(12.0))
        .child(Paragraph::new("The content has order 0. ".repeat(12)))
        .layer(Layer::new("Marker").order(-1).child(marker))
        .layer(Layer::new("Stamp").order(1).child(stamp));
    let document = Document::new().title("Layers").language("en").section(page);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/layers.pdf",
        render(&document, &Fonts::new().family(bundled::inter()?))?.bytes,
    )?;
    Ok(())
}
