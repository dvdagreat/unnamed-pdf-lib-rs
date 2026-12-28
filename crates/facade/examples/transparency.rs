//! Colors that let what is behind them show through, and a component that
//! fades as a whole.

use std::error::Error;
use std::fs;

use unnamed_pdf::{Color, Container, Document, Edges, Fonts, PageSize, Section, mm, pt, render};

const BLUE: Color = Color::rgb(0, 82, 204);

fn main() -> Result<(), Box<dyn Error>> {
    let strips = [255, 204, 153, 102, 51]
        .into_iter()
        .map(|alpha| {
            Container::new()
                .height(mm(18.0))
                .background(BLUE.with_alpha(alpha))
        })
        .fold(Container::new(), Container::child);
    let frame = Container::new()
        .height(mm(30.0))
        .background(Color::WHITE)
        .border(pt(12.0), Color::BLACK.with_alpha(128))
        .radius(mm(6.0));

    // The circles fade as one picture, so the lower one does not shine through.
    let circle = |color: Color| {
        Container::new()
            .width(mm(30.0))
            .height(mm(30.0))
            .radius(mm(15.0))
            .background(color)
    };
    let faded = Container::row()
        .opacity(0.4)
        .margin(Edges::new(mm(8.0), mm(0.0), mm(0.0), mm(0.0)))
        .child(circle(BLUE))
        .child(circle(Color::BLACK).margin(Edges::new(mm(0.0), mm(0.0), mm(0.0), mm(-10.0))));

    let document = Document::new()
        .title("Transparency")
        .language("en")
        .section(
            Section::new(PageSize::A5)
                .margin(mm(15.0))
                .background(Color::rgb(255, 221, 87))
                .child(strips)
                .child(Container::new().height(mm(8.0)))
                .child(frame)
                .child(faded),
        );

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/transparency.pdf",
        render(&document, &Fonts::new())?.bytes,
    )?;
    Ok(())
}
