use crate::{Container, Heading, Paragraph};

/// Anything that can be placed on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Component {
    Container(Container),
    Heading(Heading),
    Paragraph(Paragraph),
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
