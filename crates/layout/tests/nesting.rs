#![allow(clippy::unwrap_used)]

use document::{Cell, Container, Document, List, ListItem, PageSize, Paragraph, Section, Table};
use layout::{Layout, LayoutError, layout};
use text::{FontFamily, Fonts};

const LIMIT: usize = 64;
/// The stack that threads in most servers have.
const STACK_SIZE: usize = 2 * 1024 * 1024;

fn arrange(levels: usize, wrap: fn(Container) -> Container) -> Result<Layout, LayoutError> {
    let inner = Container::new().child(Paragraph::new("text"));
    let nested = (1..levels).fold(inner, |inner, _| wrap(inner));
    let document = Document::new().section(Section::new(PageSize::A4).child(nested));
    let fonts = Fonts::new().family(FontFamily::new("Inter", fonts::INTER.regular).unwrap());
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || layout(&document, &fonts))
        .unwrap()
        .join()
        .unwrap()
}

fn in_box(inner: Container) -> Container {
    Container::new().child(inner)
}

#[test]
fn components_can_be_nested_up_to_the_limit() {
    assert!(arrange(LIMIT, in_box).is_ok());
    let error = arrange(LIMIT + 1, in_box).unwrap_err();
    assert_eq!(error, LayoutError::NestedTooDeep { limit: LIMIT });
}

#[test]
fn deep_tables_and_lists_fit_on_the_stack() {
    let in_table = |inner| Container::new().child(Table::new().row([Cell::from(inner)]));
    let in_list = |inner| Container::new().child(List::new([ListItem::new(inner)]));
    for wrap in [in_table, in_list] {
        assert!(arrange(LIMIT / 3, wrap).is_ok());
        assert!(arrange(10 * LIMIT, wrap).is_err());
    }
}
