//! Walks through everything that can have an id, a link or text.

use document::{BoxStyle, Component, Container, TextBlock};

#[derive(Clone, Copy)]
pub(crate) enum Part<'a> {
    Box(&'a BoxStyle),
    Text(&'a TextBlock),
}

/// Calls `visit` for each part of a component in reading order. The first
/// argument is the id of the nearest component that has one.
pub(crate) fn visit_parts<'a>(
    component: &'a Component,
    around: Option<&'a str>,
    visit: &mut impl FnMut(Option<&'a str>, Part<'a>),
) {
    if let Component::Container(container) = component {
        return visit_container(container, around, visit);
    }
    let style = component.box_style();
    let element = style.id.as_deref().or(around);
    visit(element, Part::Box(style));
    match component {
        Component::Heading(heading) => visit(element, Part::Text(&heading.content)),
        Component::Paragraph(paragraph) => visit(element, Part::Text(&paragraph.content)),
        Component::List(list) => {
            for item in &list.items {
                visit_container(&item.content, element, visit);
            }
        }
        Component::Table(table) => {
            let rows = table.header.iter().chain(&table.rows);
            for cell in rows.flat_map(|row| &row.cells) {
                visit_container(&cell.content, element, visit);
            }
        }
        Component::Container(_) | Component::Divider(_) | Component::Picture(_) => {}
    }
}

fn visit_container<'a>(
    container: &'a Container,
    around: Option<&'a str>,
    visit: &mut impl FnMut(Option<&'a str>, Part<'a>),
) {
    let element = container.style.id.as_deref().or(around);
    visit(element, Part::Box(&container.style));
    for child in &container.children {
        visit_parts(child, element, visit);
    }
}
