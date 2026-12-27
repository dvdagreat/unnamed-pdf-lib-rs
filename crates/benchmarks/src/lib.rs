//! Documents that the benchmarks, stress tests and load tests have in common.

use unnamed_pdf::{
    Color, Column, Container, Document, Edges, FontError, Fonts, Heading, Image, ImageError,
    Justify, PageSize, Paragraph, Picture, Row, Section, Span, Table, TextAlign, TextStyle,
    bundled, json, mm, percent, pt,
};

pub mod usage;

const INVOICE: &str = include_str!("../../facade/examples/invoice.json");
const PHOTO: &[u8] = include_bytes!("../../../tests/images/rgb.jpg");
const ICON: &[u8] = include_bytes!("../../../tests/images/shapes.svg");
const GREEN: Color = Color::rgb(24, 121, 78);
const PALE: Color = Color::rgb(238, 246, 242);
const SENTENCE: &str = "The committee reviewed the regional figures and agreed to publish them \
    before the end of the quarter, together with a short note about the method. ";

pub fn fonts() -> Result<Fonts, FontError> {
    Ok(Fonts::new().family(bundled::inter()?))
}

/// The design of the example `invoice.json`, which has one page.
pub fn invoice_design() -> Result<Document, json::ReadError> {
    json::read(INVOICE)
}

pub const fn invoice_json() -> &'static str {
    INVOICE
}

/// One table with a repeated header and four columns.
pub fn table(rows: usize) -> Document {
    let amount = || Column::auto().align(TextAlign::Right);
    let header = Row::from(["Item", "Quantity", "Price", "Amount"]).background(GREEN);
    let table = Table::new()
        .column(Column::share(1.0))
        .column(amount())
        .column(amount())
        .column(amount())
        .stripes(PALE)
        .header(header.text_style(TextStyle {
            color: Some(Color::WHITE),
            ..TextStyle::default()
        }));
    let table = (0..rows).fold(table, |table, index| {
        table.row([
            format!("Service package {index}"),
            (index % 7 + 1).to_string(),
            format!("${}.00", index % 90 + 10),
            format!("${}.50", index * 3),
        ])
    });
    document(page().child(table))
}

/// Headings and long paragraphs, as in a report or a contract.
pub fn report(paragraphs: usize) -> Document {
    let text = SENTENCE.repeat(4);
    let section = (0..paragraphs).fold(page(), |section, index| {
        let section = if index % 5 == 0 {
            section.child(Heading::new(format!("Section {}", index / 5 + 1)))
        } else {
            section
        };
        section.child(Paragraph::new(text.clone()).margin(Edges::symmetric(mm(2.0), mm(0.0))))
    });
    document(section)
}

/// Cards in rows of three with a photo, an icon and text.
pub fn cards(count: usize) -> Result<Document, ImageError> {
    let (photo, icon) = (Image::new(PHOTO)?, Image::new(ICON)?);
    let card = |index: usize| {
        Container::new()
            .width(percent(31.0))
            .padding(mm(4.0))
            .radius(mm(2.0))
            .background(PALE)
            .child(Picture::new(photo.clone()).height(mm(20.0)))
            .child(
                Container::row()
                    .gap(mm(2.0))
                    .child(Picture::new(icon.clone()).width(mm(5.0)))
                    .child(Paragraph::new(format!("Product {index}")).bold(true)),
            )
            .child(Paragraph::new("In stock, ships within two days").size(pt(9.0)))
    };
    let rows = (0..count.div_ceil(3)).map(|row| {
        let cards = (row * 3..count.min(row * 3 + 3)).map(card);
        let style = Container::row()
            .justify(Justify::SpaceBetween)
            .margin(Edges::symmetric(mm(2.0), mm(0.0)))
            .keep_together(true);
        cards.fold(style, Container::child)
    });
    Ok(document(rows.fold(page(), Section::child)))
}

fn page() -> Section {
    let numbers = Paragraph::new("Page ")
        .span(Span::page_number())
        .span(" of ")
        .span(Span::page_count());
    Section::new(PageSize::A4).margin(mm(18.0)).footer(numbers)
}

fn document(section: Section) -> Document {
    Document::new()
        .title("Benchmark")
        .language("en")
        .section(section)
}
