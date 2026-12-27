use crate::Container;

/// Anything that can be placed on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Component {
    Container(Container),
}

impl From<Container> for Component {
    fn from(container: Container) -> Self {
        Self::Container(container)
    }
}
