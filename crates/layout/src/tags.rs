//! The meaning of the content, which screen readers use.

use document::HeadingLevel;

/// Identifies a [`Tag`] within a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagId(u32);

impl TagId {
    fn new(index: usize) -> Self {
        Self(u32::try_from(index).unwrap_or(u32::MAX))
    }

    /// The place of the tag in reading order, starting at zero.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A part of the document and its place in the outline. Parents come before their children.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub kind: TagKind,
    pub parent: Option<TagId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagKind {
    Paragraph,
    Heading(HeadingLevel),
    Link,
    Table,
    TableHeader,
    TableBody,
    TableRow,
    List(ListNumbering),
    ListItem,
    /// The number or other text in front of an item.
    ListLabel,
    ListBody,
    Figure {
        description: Option<String>,
    },
    TableCell {
        names: Option<CellNames>,
        column_span: usize,
        row_span: usize,
    },
}

/// What is in front of the items of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListNumbering {
    None,
    Disc,
    Circle,
    Square,
    Decimal,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
}

/// What a header cell names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellNames {
    Row,
    Column,
}

/// All tags of a document in reading order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags(Vec<Tag>);

impl Tags {
    pub(crate) fn add(&mut self, kind: TagKind, parent: Option<TagId>) -> TagId {
        let id = TagId::new(self.0.len());
        self.0.push(Tag { kind, parent });
        id
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (TagId, &Tag)> + ExactSizeIterator {
        self.0
            .iter()
            .enumerate()
            .map(|(index, tag)| (TagId::new(index), tag))
    }
}

impl std::ops::Index<TagId> for Tags {
    type Output = Tag;

    fn index(&self, id: TagId) -> &Tag {
        &self.0[id.index()]
    }
}
