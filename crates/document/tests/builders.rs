use document::{Container, Dimension, Document, Edges, percent};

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
