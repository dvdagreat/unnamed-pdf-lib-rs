//! Boxes with backgrounds, borders and rounded corners.

use std::error::Error;
use std::fs;

use unnamed_pdf::{Color, Container, Corners, Document, Fonts, PageSize, Section, mm, pt, render};

const NAVY: Color = Color::rgb(27, 54, 93);
const SAND: Color = Color::rgb(238, 226, 205);
const CORAL: Color = Color::rgb(232, 111, 81);

fn main() -> Result<(), Box<dyn Error>> {
    let spacer = || Container::new().height(mm(6.0));

    let square = Container::new().height(mm(20.0)).background(NAVY);
    let bordered = Container::new()
        .width(mm(100.0))
        .height(mm(25.0))
        .background(SAND)
        .border(pt(3.0), NAVY)
        .radius(mm(4.0));
    let ticket = Container::new()
        .height(mm(25.0))
        .border(pt(6.0), CORAL)
        .radius(Corners::new(mm(12.0), mm(0.0), mm(12.0), mm(0.0)));
    let pill = Container::new()
        .width(mm(60.0))
        .height(mm(14.0))
        .background(CORAL)
        .radius(mm(100.0));
    let nested = Container::new()
        .background(NAVY)
        .border(pt(8.0), SAND)
        .radius(mm(5.0))
        .child(Container::new().height(mm(12.0)).background(CORAL))
        .child(Container::new().height(mm(12.0)));

    let section = [square, bordered, ticket, pill, nested].into_iter().fold(
        Section::new(PageSize::A5).margin(mm(15.0)),
        |section, component| section.child(component).child(spacer()),
    );
    let document = Document::new()
        .title("Boxes")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/boxes.pdf",
        render(&document, &Fonts::new())?.bytes,
    )?;
    Ok(())
}
