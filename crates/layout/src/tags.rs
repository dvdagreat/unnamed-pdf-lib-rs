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
pub struct Tags {
    /// How many tags come before these. A complete document has none.
    first: usize,
    tags: Vec<Tag>,
}

impl Tags {
    /// For a part of a document that follows this many tags.
    pub(crate) const fn starting_at(first: usize) -> Self {
        Self {
            first,
            tags: Vec::new(),
        }
    }

    pub(crate) const fn first(&self) -> usize {
        self.first
    }

    pub(crate) const fn len(&self) -> usize {
        self.tags.len()
    }

    pub(crate) fn add(&mut self, kind: TagKind, parent: Option<TagId>) -> TagId {
        let id = TagId::new(self.first + self.tags.len());
        self.tags.push(Tag { kind, parent });
        id
    }

    /// Adds the tags of the next part.
    pub(crate) fn append(&mut self, mut next: Self) {
        if self.tags.is_empty() {
            self.tags = next.tags;
        } else {
            self.tags.append(&mut next.tags);
        }
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (TagId, &Tag)> + ExactSizeIterator {
        self.tags
            .iter()
            .enumerate()
            .map(|(index, tag)| (TagId::new(self.first + index), tag))
    }
}

impl std::ops::Index<TagId> for Tags {
    type Output = Tag;

    fn index(&self, id: TagId) -> &Tag {
        &self.tags[id.index() - self.first]
    }
}
