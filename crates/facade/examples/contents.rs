//! A report with a table of contents and references to pages in the text.

use std::error::Error;
use std::fs;

use unnamed_pdf::{
    Align, Color, Container, Divider, Document, Edges, Fonts, Heading, HeadingLevel, Justify,
    LinePattern, PageSize, Paragraph, Section, Span, bundled, mm, pt, render,
};

const GRAY: Color = Color::rgb(107, 114, 128);
const CHAPTERS: [(&str, &str, usize); 5] = [
    ("summary", "Summary", 3),
    ("sales", "Sales by region", 14),
    ("products", "Products", 8),
    ("staff", "Staff and offices", 11),
    ("outlook", "Outlook", 4),
];

/// A title, a dotted line and the number of the page. All of it can be clicked.
fn entry(id: &str, title: &str) -> Container {
    let dots = Divider::new()
        .pattern(LinePattern::Dotted)
        .thickness(pt(1.0))
        .color(GRAY)
        .grow(1.0)
        .margin(Edges::new(mm(0.0), mm(2.0), pt(3.5), mm(2.0)));
    Container::row()
        .align(Align::End)
        .margin(Edges::symmetric(mm(1.5), mm(0.0)))
        .link(format!("#{id}").as_str())
        .child(Paragraph::new(title))
        .child(dots)
        .child(Paragraph::new(Span::page_of(id)))
}

fn text(text: &str) -> Paragraph {
    Paragraph::new(text).margin(Edges::new(mm(0.0), mm(0.0), mm(3.0), mm(0.0)))
}

fn chapter(page: Section, (id, title, paragraphs): (&str, &str, usize)) -> Section {
    let heading = Heading::new(title)
        .level(HeadingLevel::Two)
        .id(id)
        .margin(Edges::symmetric(mm(4.0), mm(0.0)));
    let more = "Sales grew in every region, and the new product was well received. ".repeat(5);
    (0..paragraphs).fold(page.child(heading), |page, _| page.child(text(&more)))
}

fn main() -> Result<(), Box<dyn Error>> {
    let numbers = Paragraph::new("Page ")
        .span(Span::page_number())
        .span(" of ")
        .span(Span::page_count())
        .size(pt(9.0));
    let footer = Container::row().justify(Justify::Center).child(numbers);
    let page = || {
        Section::new(PageSize::A5)
            .margin(mm(20.0))
            .footer(footer.clone())
    };

    let contents = page().child(Heading::new("Yearly report")).child(
        Paragraph::new("Contents")
            .bold(true)
            .margin(Edges::symmetric(mm(3.0), mm(0.0))),
    );
    let contents = CHAPTERS.iter().fold(contents, |page, (id, title, _)| {
        page.child(entry(id, title))
    });

    let advice = text("This report has ")
        .span(Span::page_count())
        .span(" pages. Readers in a hurry can go on with the outlook, see page ")
        .span(Span::page_of("outlook").link("#outlook").underline(true))
        .span(".");
    let chapters = CHAPTERS.into_iter().fold(page().child(advice), chapter);

    let document = Document::new()
        .title("Yearly report")
        .language("en")
        .section(contents)
        .section(chapters);

    fs::create_dir_all("target/examples-output")?;
    fs::write(
        "target/examples-output/contents.pdf",
        render(&document, &Fonts::new().family(bundled::inter()?))?.bytes,
    )?;
    Ok(())
}
