//! A header with a line below it and a footer with page numbers, on every page.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Container, Divider, Document, Edges, Fonts, Justify, PageSize, Paragraph, Section, Span,
    bundled, mm, pt, render,
};

fn main() -> Result<(), Box<dyn Error>> {
    let names = Container::row()
        .justify(Justify::SpaceBetween)
        .align(Align::Center)
        .child(Paragraph::new("Yearly report").bold(true))
        .child(Paragraph::new("Example Studio"));
    let header = Container::new()
        .child(names)
        .child(Divider::new().margin(Edges::new(mm(2.0), mm(0.0), mm(0.0), mm(0.0))));
    let numbers = Paragraph::new("Page ")
        .span(Span::page_number())
        .span(" of ")
        .span(Span::page_count())
        .size(pt(9.0));
    let footer = Container::row().justify(Justify::Center).child(numbers);

    let page = Section::new(PageSize::A5)
        .margin(Edges::symmetric(mm(25.0), mm(15.0)))
        .header(header)
        .footer(footer);
    let text = "Sales grew in every region, and the new product was well received. ".repeat(6);
    let page = (0..9).fold(page, |page, _| {
        page.child(Paragraph::new(text.as_str()).margin(Edges::new(
            mm(0.0),
            mm(0.0),
            mm(4.0),
            mm(0.0),
        )))
    });

    let document = Document::new()
        .title("Headers and footers")
        .language("en")
        .section(page);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/headers_and_footers.pdf",
        render(&document, &Fonts::new().family(bundled::inter()?))?.bytes,
    )?;
    Ok(())
}
