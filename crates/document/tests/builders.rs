use document::{
    Cell, Component, Container, Dimension, Document, Edges, ListItem, Paragraph, Row, Span,
    TextAlign, TextStyle, percent, pt,
};

#[test]
fn facts_about_a_document_are_collected() {
    let document = Document::new()
        .title("Title")
        .author("Author")
        .subject("Subject")
        .keyword("one")
        .keyword("two")
        .language("en");
    let facts = &document.metadata;
    assert_eq!(facts.title.as_deref(), Some("Title"));
    assert_eq!(facts.author.as_deref(), Some("Author"));
    assert_eq!(facts.subject.as_deref(), Some("Subject"));
    assert_eq!(facts.keywords, ["one", "two"]);
    assert_eq!(facts.language.as_deref(), Some("en"));
}

#[test]
fn one_margin_counts_for_every_side() {
    let expected = Edges::all(percent(10.0));
    assert_eq!(
        Container::new().margin(percent(10.0)).style.margin,
        expected
    );
    let centered = Container::new().margin(Dimension::Auto).style.margin;
    assert_eq!(centered, Edges::all(Dimension::Auto));
}

#[test]
fn text_becomes_a_cell_or_a_list_item() {
    let cell = Cell::new(Paragraph::new("Text"));
    assert_eq!(Cell::from("Text"), cell);
    assert_eq!(Cell::from(Span::new("Text")), cell);
    assert_eq!(Cell::from(Component::from(Paragraph::new("Text"))), cell);
    assert_eq!(Row::from(vec!["Text"]).cells, [cell]);

    let item = ListItem::new(Paragraph::new("Text"));
    assert_eq!(ListItem::from("Text"), item);
    assert_eq!(ListItem::from(Span::new("Text")), item);
    assert_eq!(ListItem::from(Paragraph::new("Text")), item);
}

#[test]
fn rows_and_cells_keep_their_settings() {
    let small = TextStyle {
        size: Some(pt(7.0)),
        ..TextStyle::default()
    };
    assert_eq!(Row::default().text_style(small.clone()).text_style, small);

    let cell = Cell::from("Text");
    let content = cell.content.clone();
    let expected = [
        content.clone().text_style(small.clone()),
        content.clone().text_align(TextAlign::Right),
        content.id("total"),
    ];
    let found = [
        cell.clone().text_style(small),
        cell.clone().align(TextAlign::Right),
        cell.id("total"),
    ];
    assert_eq!(found.map(|cell| cell.content), expected);
}
