//! Tables with automatic columns, spans, lines, stripes and repeating headers.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Cell, Color, Column, Document, Edges, Fonts, Heading, HeadingLevel, PageSize, Paragraph, Row,
    Section, Table, TextAlign, TextStyle, VerticalAlign, bundled, mm, pt, render,
};

const BLUE: Color = Color::rgb(36, 72, 130);
const PALE: Color = Color::rgb(238, 243, 250);
const LINE: Color = Color::rgb(185, 195, 210);

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);

    let mut long = Table::new()
        .column(Column::auto())
        .column(Column::share(1.0))
        .column(Column::auto().align(TextAlign::Right))
        .column(Column::auto().align(TextAlign::Right))
        .stripes(PALE)
        .row_lines(pt(0.5), LINE)
        .header(
            Row::from(["Code", "Description", "Hours", "Amount"])
                .background(BLUE)
                .text_style(TextStyle {
                    color: Some(Color::WHITE),
                    ..TextStyle::default()
                }),
        );
    for number in 1..=40 {
        let description = if number % 6 == 0 {
            "A longer description that needs more than one line, so this row is taller"
        } else {
            "Design work"
        };
        long = long.row([
            format!("A-{number:03}"),
            description.to_owned(),
            (number % 8 + 1).to_string(),
            format!("${}.00", (number % 8 + 1) * 85),
        ]);
    }

    let spans = Table::new()
        .margin(Edges::new(mm(4.0), mm(0.0), mm(8.0), mm(0.0)))
        .border(pt(1.0), BLUE)
        .grid_lines(pt(0.5), LINE)
        .vertical_align(VerticalAlign::Middle)
        .header(["Region", "Quarter", "Sales"])
        .row(
            Row::new([Cell::from("North").row_span(2).names_row()])
                .cell("First")
                .cell("120"),
        )
        .row(["Second", "135"])
        .row(
            Row::new([Cell::from("South").names_row()])
                .cell(Cell::new(Paragraph::new("Opens next year").italic(true)).column_span(2)),
        );

    let title = |text: &str| Heading::new(text).level(HeadingLevel::Two);
    let document = Document::new()
        .title("Tables")
        .language("en")
        .text_style(TextStyle {
            size: Some(pt(10.0)),
            ..TextStyle::default()
        })
        .section(
            Section::new(PageSize::A5)
                .margin(mm(15.0))
                .child(Heading::new("Tables"))
                .child(title("Spans and lines"))
                .child(spans)
                .child(title("Many rows"))
                .child(long.margin(Edges::new(mm(4.0), mm(0.0), mm(0.0), mm(0.0)))),
        );

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/table.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
