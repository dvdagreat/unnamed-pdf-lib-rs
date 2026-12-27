use crate::{BoxStyle, Container, Divider, Heading, List, Paragraph, Picture, Table};

/// Anything that can be placed on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Component {
    Container(Container),
    Divider(Divider),
    Heading(Heading),
    List(Box<List>),
    Paragraph(Paragraph),
    Picture(Picture),
    Table(Box<Table>),
}

impl Component {
    /// The components directly inside, in reading order.
    pub fn children(&self) -> Vec<&Self> {
        match self {
            Self::Container(container) => container.children.iter().collect(),
            Self::List(list) => {
                let contents = list.items.iter().map(|item| &item.content);
                contents.flat_map(|content| &content.children).collect()
            }
            Self::Table(table) => {
                let rows = table.header.iter().chain(&table.rows);
                rows.flat_map(|row| &row.cells)
                    .flat_map(|cell| &cell.content.children)
                    .collect()
            }
            Self::Divider(_) | Self::Heading(_) | Self::Paragraph(_) | Self::Picture(_) => {
                Vec::new()
            }
        }
    }

    pub fn box_style(&self) -> &BoxStyle {
        match self {
            Self::Container(container) => &container.style,
            Self::Divider(divider) => &divider.style,
            Self::Heading(heading) => &heading.content.box_style,
            Self::List(list) => &list.style,
            Self::Paragraph(paragraph) => &paragraph.content.box_style,
            Self::Picture(picture) => &picture.style,
            Self::Table(table) => &table.style,
        }
    }
}

impl From<Container> for Component {
    fn from(container: Container) -> Self {
        Self::Container(container)
    }
}

impl From<Divider> for Component {
    fn from(divider: Divider) -> Self {
        Self::Divider(divider)
    }
}

impl From<Heading> for Component {
    fn from(heading: Heading) -> Self {
        Self::Heading(heading)
    }
}

impl From<List> for Component {
    fn from(list: List) -> Self {
        Self::List(Box::new(list))
    }
}

impl From<Paragraph> for Component {
    fn from(paragraph: Paragraph) -> Self {
        Self::Paragraph(paragraph)
    }
}

impl From<Table> for Component {
    fn from(table: Table) -> Self {
        Self::Table(Box::new(table))
    }
}

impl From<Picture> for Component {
    fn from(picture: Picture) -> Self {
        Self::Picture(picture)
    }
}
