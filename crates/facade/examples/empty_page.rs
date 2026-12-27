//! Writes one page with a background color.

use std::error::Error;
use std::fs;

use unnamed_pdf::{Color, Document, Fonts, PageSize, Section, mm, render};

fn main() -> Result<(), Box<dyn Error>> {
    let document = Document::new()
        .title("Empty page")
        .language("en")
        .author("unnamed-pdf")
        .subject("Page size and background")
        .keyword("example")
        .keyword("page")
        .section(
            Section::new(PageSize::A4)
                .margin(mm(20.0))
                .background(Color::rgb(250, 244, 230)),
        );

    let output = render(&document, &Fonts::new())?;
    for warning in &output.warnings {
        eprintln!("warning: {warning}");
    }
    fs::create_dir_all("target/examples-output")?;
    fs::write("target/examples-output/empty_page.pdf", output.bytes)?;
    Ok(())
}
