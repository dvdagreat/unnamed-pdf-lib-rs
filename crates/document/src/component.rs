use crate::{BoxStyle, Container, Heading, Paragraph, Picture, Table};

/// Anything that can be placed on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Component {
    Container(Container),
    Heading(Heading),
    Paragraph(Paragraph),
    Picture(Picture),
    Table(Table),
}

impl Component {
    pub fn box_style(&self) -> &BoxStyle {
        match self {
            Self::Container(container) => &container.style,
            Self::Heading(heading) => &heading.content.box_style,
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

impl From<Heading> for Component {
    fn from(heading: Heading) -> Self {
        Self::Heading(heading)
    }
}

impl From<Paragraph> for Component {
    fn from(paragraph: Paragraph) -> Self {
        Self::Paragraph(paragraph)
    }
}

impl From<Table> for Component {
    fn from(table: Table) -> Self {
        Self::Table(table)
    }
}

impl From<Picture> for Component {
    fn from(picture: Picture) -> Self {
        Self::Picture(picture)
    }
}
