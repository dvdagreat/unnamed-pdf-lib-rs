//! An invoice that grows over several pages, with a header, footer, page
//! numbers, watermark and a stamp on its own layer.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Color, Container, Document, Edges, Fonts, Heading, Justify, Layer, PageSize, Paragraph,
    Position, Section, Span, TextAlign, TextStyle, Watermark, bundled, mm, percent, pt, render,
};

const INK: Color = Color::rgb(33, 37, 41);
const GRAY: Color = Color::rgb(105, 112, 120);
const GREEN: Color = Color::rgb(24, 121, 78);
const PALE: Color = Color::rgb(238, 246, 242);
const ITEMS: u32 = 48;
const TAX_PERCENT: u32 = 18;

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new().family(bundled::inter()?);

    let mut section = Section::new(PageSize::A4)
        .margin(Edges::new(mm(28.0), mm(18.0), mm(22.0), mm(18.0)))
        .header(header())
        .footer(footer())
        .layer(Layer::new("Stamp").child(stamp()))
        .child(title())
        .child(
            row(["Item", "Quantity", "Price", "Amount"])
                .background(GREEN)
                .keep_with_next(true),
        );
    let mut total = 0;
    for number in 1..=ITEMS {
        let (quantity, price) = (number % 5 + 1, 250 + number * 35);
        total += quantity * price;
        let line = row([
            &format!("Service package {number}"),
            &quantity.to_string(),
            &money(price),
            &money(quantity * price),
        ])
        .keep_together(true);
        section = section.child(if number % 2 == 0 {
            line.background(PALE)
        } else {
            line
        });
    }
    section = section.child(summary(total));

    let document = Document::new()
        .title("Invoice 2026-0142")
        .language("en")
        .text_style(TextStyle {
            size: Some(pt(10.0)),
            color: Some(INK),
            ..TextStyle::default()
        })
        .watermark(
            Watermark::new(
                Paragraph::new("SAMPLE")
                    .size(pt(110.0))
                    .bold(true)
                    .color(Color::BLACK.with_alpha(12)),
            )
            .rotate(-45.0),
        )
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/invoice.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}

fn header() -> Container {
    Container::row()
        .justify(Justify::SpaceBetween)
        .align(Align::Center)
        .child(
            Paragraph::new("Example Studio")
                .bold(true)
                .size(pt(14.0))
                .color(GREEN),
        )
        .child(Paragraph::new("Invoice 2026-0142").color(GRAY))
}

fn footer() -> Container {
    Container::row()
        .justify(Justify::SpaceBetween)
        .child(
            Paragraph::new("Payment is due within 30 days.")
                .size(pt(8.0))
                .color(GRAY),
        )
        .child(
            Paragraph::new("Page ")
                .span(Span::page_number())
                .span(" of ")
                .span(Span::page_count())
                .size(pt(8.0))
                .color(GRAY),
        )
}

fn title() -> Container {
    let address = |label: &str, lines: &str| {
        Container::new()
            .grow(1.0)
            .basis(mm(0.0))
            .child(Paragraph::new(label).color(GRAY).size(pt(8.0)))
            .child(Paragraph::new(lines))
    };
    Container::new()
        .margin(Edges::new(mm(0.0), mm(0.0), mm(8.0), mm(0.0)))
        .child(Heading::new("Invoice"))
        .child(
            Container::row()
                .gap(mm(10.0))
                .margin(Edges::new(mm(4.0), mm(0.0), mm(0.0), mm(0.0)))
                .child(address(
                    "FROM",
                    "Example Studio\n12 Sample Street\nPune 411001",
                ))
                .child(address("TO", "Sample Customer\n7 Test Road\nMumbai 400001")),
        )
}

fn row(cells: [&str; 4]) -> Container {
    const WIDTHS: [f32; 4] = [46.0, 14.0, 18.0, 22.0];

    let is_header = cells[0] == "Item";
    let mut row = Container::row().padding(Edges::symmetric(mm(2.2), mm(3.0)));
    for (index, (cell, width)) in cells.into_iter().zip(WIDTHS).enumerate() {
        let mut text = Paragraph::new(cell)
            .width(percent(width))
            .align(if index == 0 {
                TextAlign::Left
            } else {
                TextAlign::Right
            });
        if is_header {
            text = text.bold(true).color(Color::WHITE);
        }
        row = row.child(text);
    }
    row
}

fn summary(total: u32) -> Container {
    let tax = total * TAX_PERCENT / 100;
    let line = |label: &str, amount: u32| {
        Container::row()
            .justify(Justify::SpaceBetween)
            .padding(mm(1.5))
            .child(Paragraph::new(label))
            .child(Paragraph::new(money(amount)))
    };
    Container::new()
        .width(mm(75.0))
        .margin(Edges::new(mm(6.0), mm(0.0), mm(0.0), mm(99.0)))
        .keep_together(true)
        .child(line("Subtotal", total))
        .child(line(&format!("Tax {TAX_PERCENT}%"), tax))
        .child(
            Container::row()
                .justify(Justify::SpaceBetween)
                .padding(mm(3.0))
                .radius(mm(2.0))
                .background(GREEN)
                .child(Paragraph::new("Total due").bold(true).color(Color::WHITE))
                .child(
                    Paragraph::new(money(total + tax))
                        .bold(true)
                        .color(Color::WHITE),
                ),
        )
}

fn stamp() -> Container {
    Container::new()
        .position(Position::Absolute)
        .top(mm(4.0))
        .right(mm(0.0))
        .padding(Edges::symmetric(mm(2.0), mm(5.0)))
        .border(pt(2.5), GREEN)
        .radius(mm(2.0))
        .child(
            Paragraph::new("PAID")
                .bold(true)
                .size(pt(20.0))
                .color(GREEN),
        )
}

fn money(amount: u32) -> String {
    let digits = amount.to_string();
    let grouped: Vec<&str> = digits
        .as_bytes()
        .rchunks(3)
        .rev()
        .filter_map(|group| std::str::from_utf8(group).ok())
        .collect();
    format!("${}.00", grouped.join(","))
}
