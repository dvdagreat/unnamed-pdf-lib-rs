//! The meaning of the content, which screen readers use.

use document::HeadingLevel;

/// Identifies a [`Tag`] within a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TagId(usize);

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
    Table,
    TableHeader,
    TableBody,
    TableRow,
    Figure {
        description: Option<String>,
    },
    TableCell {
        names: Option<CellNames>,
        column_span: usize,
        row_span: usize,
    },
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
        self.0.push(Tag { kind, parent });
        TagId(self.0.len() - 1)
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (TagId, &Tag)> {
        self.0
            .iter()
            .enumerate()
            .map(|(index, tag)| (TagId(index), tag))
    }
}

impl std::ops::Index<TagId> for Tags {
    type Output = Tag;

    fn index(&self, id: TagId) -> &Tag {
        &self.0[id.0]
    }
}
