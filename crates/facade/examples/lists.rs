//! Lists with bullets, numbers and other lists inside.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Color, Container, Document, Edges, FontFamily, Fonts, Heading, HeadingLevel, List, ListItem,
    ListMarker, PageSize, Paragraph, Section, Span, Table, TextStyle, bundled, mm, pt, render,
};

const HEBREW: &[u8] = include_bytes!("../../../tests/fonts/NotoSansHebrew-Regular.ttf");
const LONG_TEXT: &str = "An item can have as much text as it needs. The lines below the first \
    one start at the same place, so the bullet or number stands alone at the side.";

fn title(text: &str) -> Heading {
    Heading::new(text)
        .level(HeadingLevel::Two)
        .size(pt(14.0))
        .margin(Edges::symmetric(mm(4.0), mm(0.0)))
}

fn main() -> Result<(), Box<dyn Error>> {
    let fonts = Fonts::new()
        .family(bundled::inter()?)
        .family(FontFamily::new("Hebrew", HEBREW)?);

    let nested =
        List::new(["Apples", "Pears"]).item(ListItem::new(Paragraph::new("Berries")).child(
            List::new(["Strawberries"]).item(
                ListItem::new(Paragraph::new("Cherries")).child(List::new(["Sweet", "Sour"])),
            ),
        ));
    let accent = TextStyle {
        color: Some(Color::rgb(219, 39, 119)),
        bold: Some(true),
        ..TextStyle::default()
    };
    let numbered = List::numbered(["Fill in the form", LONG_TEXT, "Send it"])
        .gap(pt(6.0))
        .marker_style(accent);
    let mixed = List::new([Span::new("Bold item").bold(true)])
        .item(
            ListItem::new(Paragraph::new("An item with a table"))
                .child(Table::new().row(["Size", "Price"]).row(["Small", "$4"])),
        )
        .item(ListItem::new(
            Container::new()
                .padding(pt(6.0))
                .background(Color::rgb(236, 244, 255))
                .child(Paragraph::new("An item in a box")),
        ))
        .item(ListItem::from("Done").marker(ListMarker::Text("->".to_owned())));
    let markers = [
        ListMarker::Square,
        ListMarker::LowerLetter,
        ListMarker::UpperLetter,
        ListMarker::LowerRoman,
        ListMarker::UpperRoman,
    ]
    .into_iter()
    .fold(Container::row().gap(mm(10.0)), |row, marker| {
        row.child(List::new(["One", "Two", "Three"]).marker(marker).start(8))
    });

    let long = (1..=60).map(|number| format!("Item {number}. {LONG_TEXT}"));
    let section = Section::new(PageSize::A4)
        .margin(mm(20.0))
        .child(Heading::new("Lists"))
        .child(title("Bullets"))
        .child(nested)
        .child(title("Numbers"))
        .child(numbered)
        .child(title("Any content"))
        .child(mixed)
        .child(title("Markers"))
        .child(markers)
        .child(title("Right to left"))
        .child(List::numbered(["תפוחים ואגסים", "דובדבנים"]))
        .child(title("Over several pages"))
        .child(List::numbered(long).start(98).gap(pt(4.0)));
    let document = Document::new()
        .title("Lists")
        .language("en")
        .section(section);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/lists.pdf",
        render(&document, &fonts)?.bytes,
    )?;
    Ok(())
}
