//! Writes the tag tree, which tells screen readers what the content means.

use document::HeadingLevel;
use layout::{CellNames, Tag, TagId, TagKind, Tags};
use pdf_writer::types::{ListNumbering, StructRole, TableHeaderScope};
use pdf_writer::writers::{StructChildren, StructElement, StructTreeRoot};
use pdf_writer::{Finish, Rect, Ref, TextStr};

use crate::objects::ObjectWriter;

/// Links the content of the pages to the tags of the document.
pub(crate) struct TagWriter<'a> {
    tags: &'a Tags,
    /// Where the content of each tag is drawn.
    parts: Vec<(TagId, TagPart)>,
    /// What the numbers that pages and links refer to stand for.
    owners: Vec<Owner>,
    /// How many parts were drawn so far.
    drawn: u32,
}

enum Owner {
    /// The tags on a page or in a group, by the number that it gives them.
    Content(Vec<TagId>),
    Link(TagId),
}

struct TagPart {
    page: Ref,
    /// Sorts parts in the order in which they are drawn.
    order: u32,
    content: PartContent,
}

enum PartContent {
    Drawn {
        /// Number of the part on its page or in its group.
        marker: i32,
        group: Option<Ref>,
        area: Option<Rect>,
    },
    /// The clickable area of a link.
    Link(Ref),
}

/// A tag whose content is on a page.
pub(crate) struct DrawnTag {
    pub(crate) tag: TagId,
    /// Where an image is.
    pub(crate) area: Option<Rect>,
    pub(crate) order: u32,
}

impl<'a> TagWriter<'a> {
    pub(crate) fn new(tags: &'a Tags) -> Self {
        Self {
            tags,
            parts: Vec::new(),
            owners: Vec::new(),
            drawn: 0,
        }
    }

    pub(crate) fn role(&self, id: TagId) -> StructRole {
        struct_role(&self.tags[id].kind)
    }

    pub(crate) fn next_order(&mut self) -> u32 {
        self.drawn += 1;
        self.drawn
    }

    /// Adds the content of a page, or of a group on it, and returns the number
    /// that the page or group refers to it by.
    pub(crate) fn add_content(
        &mut self,
        page: Ref,
        group: Option<Ref>,
        content: Vec<DrawnTag>,
    ) -> i32 {
        for (marker, drawn) in (0..).zip(&content) {
            let part = TagPart {
                page,
                order: drawn.order,
                content: PartContent::Drawn {
                    marker,
                    group,
                    area: drawn.area,
                },
            };
            self.parts.push((drawn.tag, part));
        }
        let tags = content.into_iter().map(|drawn| drawn.tag).collect();
        self.add_owner(Owner::Content(tags))
    }

    /// Adds a clickable area and returns the number that it refers to its tag by.
    pub(crate) fn add_link(&mut self, tag: TagId, page: Ref, area: Ref) -> i32 {
        let part = TagPart {
            page,
            order: self.next_order(),
            content: PartContent::Link(area),
        };
        self.parts.push((tag, part));
        self.add_owner(Owner::Link(tag))
    }

    fn add_owner(&mut self, owner: Owner) -> i32 {
        self.owners.push(owner);
        as_number(self.owners.len() - 1)
    }

    pub(crate) fn write(
        mut self,
        pdf: &mut ObjectWriter,
        tree: Ref,
        document: Ref,
        next: &mut Ref,
    ) {
        self.parts.sort_by_key(|(tag, part)| (*tag, part.order));
        let (ids, children) = self.used_tags(next);
        let owners: Vec<Ref> = self
            .owners
            .iter()
            .map(|owner| match owner {
                Owner::Content(tags) => {
                    let list = next.bump();
                    let elements = tags.iter().filter_map(|tag| ids[tag.index()]);
                    pdf.object().indirect(list).array().items(elements);
                    list
                }
                Owner::Link(tag) => ids[tag.index()].unwrap_or(document),
            })
            .collect();
        write_root(pdf, tree, document, &owners);

        let mut element = pdf.object().struct_element(document);
        element.kind(StructRole::Document).parent(tree);
        let mut top_level = element.children();
        for (_, child) in entries_of(&children, None) {
            top_level.struct_element(child.element);
        }
        top_level.finish();
        element.finish();

        for (id, tag) in self.tags.iter() {
            let Some(reference) = ids[id.index()] else {
                continue;
            };
            let parent = tag.parent.and_then(|parent| ids[parent.index()]);
            let mut element = pdf.object().struct_element(reference);
            element
                .kind(struct_role(&tag.kind))
                .parent(parent.unwrap_or(document));
            write_attributes(&mut element, &tag.kind);
            self.write_figure(&mut element, id, &tag.kind);
            let mut inside = element.children();
            for item in self.items_in_order(id, entries_of(&children, Some(id))) {
                match item {
                    Item::Tag(child) => {
                        inside.struct_element(child);
                    }
                    Item::Part(part) => write_part(&mut inside, part),
                }
            }
        }
    }

    /// The content of a tag and the tags inside it. If it has both, such as a
    /// paragraph with a link, they are sorted by where they are drawn.
    fn items_in_order(&self, id: TagId, children: &[(Option<TagId>, Child)]) -> Vec<Item<'_>> {
        let parts = entries_of(&self.parts, id);
        let mut items: Vec<Item<'_>> = parts.iter().map(|(_, part)| Item::Part(part)).collect();
        items.extend(children.iter().map(|(_, child)| Item::Tag(child.element)));
        if parts.is_empty() || children.is_empty() {
            return items;
        }
        let places = parts.iter().map(|(_, part)| part.order);
        let places_of_children = children.iter().map(|(_, child)| {
            let first = entries_of(&self.parts, child.tag).first();
            first.map_or(u32::MAX, |(_, part)| part.order)
        });
        let places: Vec<u32> = places.chain(places_of_children).collect();
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_key(|&index| places[index]);
        order.into_iter().map(|index| items[index]).collect()
    }

    fn write_figure(&self, element: &mut StructElement<'_>, id: TagId, kind: &TagKind) {
        let TagKind::Figure { description } = kind else {
            return;
        };
        if let Some(description) = description {
            element.alt(TextStr(description));
        }
        let first = entries_of(&self.parts, id).first();
        if let Some((_, part)) = first
            && let PartContent::Drawn {
                area: Some(area), ..
            } = part.content
        {
            element.attributes().push().layout().bbox(area);
        }
    }

    /// Numbers the tags that have content and lists the children of each.
    fn used_tags(&self, next: &mut Ref) -> (Vec<Option<Ref>>, Children) {
        let count = self.tags.iter().len();
        let mut is_used = vec![false; count];
        for (tag, _) in &self.parts {
            is_used[tag.index()] = true;
        }
        for (id, tag) in self.tags.iter().rev() {
            is_used[id.index()] |= is_needed_when_empty(tag);
            if let Some(parent) = tag.parent {
                is_used[parent.index()] |= is_used[id.index()];
            }
        }

        let mut ids = vec![None; count];
        let mut children = Vec::with_capacity(count);
        for (id, tag) in self.tags.iter().filter(|(id, _)| is_used[id.index()]) {
            let reference = next.bump();
            ids[id.index()] = Some(reference);
            let child = Child {
                tag: id,
                element: reference,
            };
            children.push((tag.parent, child));
        }
        children.sort_by_key(|&(parent, _)| parent);
        (ids, children)
    }
}

/// Sorted by the tag they are in. Tags without one belong to the document.
type Children = Vec<(Option<TagId>, Child)>;

/// A tag inside of another one or of the document.
struct Child {
    tag: TagId,
    element: Ref,
}

#[derive(Clone, Copy)]
enum Item<'a> {
    Tag(Ref),
    Part(&'a TagPart),
}

fn write_part(inside: &mut StructChildren<'_>, part: &TagPart) {
    match part.content {
        PartContent::Drawn { marker, group, .. } => {
            let mut reference = inside.marked_content_ref();
            reference.page(part.page);
            if let Some(group) = group {
                reference.stream(group);
            }
            reference.marked_content_id(marker);
        }
        PartContent::Link(area) => {
            inside.object_ref().page(part.page).object(area);
        }
    }
}

/// Finds the entries of one tag in a sorted list.
fn entries_of<K: Ord + Copy, V>(sorted: &[(K, V)], key: K) -> &[(K, V)] {
    let start = sorted.partition_point(|&(other, _)| other < key);
    let count = sorted[start..].partition_point(|&(other, _)| other == key);
    &sorted[start..start + count]
}

/// Every row of a table needs all its cells.
fn is_needed_when_empty(tag: &Tag) -> bool {
    matches!(tag.kind, TagKind::TableCell { .. })
}

fn write_root(pdf: &mut ObjectWriter, tree: Ref, document: Ref, owners: &[Ref]) {
    let mut root = pdf.object().indirect(tree).start::<StructTreeRoot>();
    root.child(document)
        .parent_tree_next_key(as_number(owners.len()));
    let mut parents = root.parent_tree();
    let mut numbers = parents.nums();
    for (number, &owner) in (0..).zip(owners) {
        numbers.insert(number, owner);
    }
}

fn write_attributes(element: &mut StructElement<'_>, kind: &TagKind) {
    if let TagKind::List(numbering) = kind {
        let mut attributes = element.attributes();
        attributes
            .push()
            .list()
            .list_numbering(list_numbering(*numbering));
        return;
    }
    let TagKind::TableCell {
        names,
        column_span,
        row_span,
    } = kind
    else {
        return;
    };
    let is_plain = names.is_none() && *column_span == 1 && *row_span == 1;
    if is_plain {
        return;
    }
    let mut attributes = element.attributes();
    let mut table = attributes.push().table();
    if let Some(names) = names {
        table.scope(match names {
            CellNames::Row => TableHeaderScope::Row,
            CellNames::Column => TableHeaderScope::Column,
        });
    }
    if *column_span > 1 {
        table.col_span(as_number(*column_span));
    }
    if *row_span > 1 {
        table.row_span(as_number(*row_span));
    }
}

const fn list_numbering(numbering: layout::ListNumbering) -> ListNumbering {
    match numbering {
        layout::ListNumbering::None => ListNumbering::None,
        layout::ListNumbering::Disc => ListNumbering::Disc,
        layout::ListNumbering::Circle => ListNumbering::Circle,
        layout::ListNumbering::Square => ListNumbering::Square,
        layout::ListNumbering::Decimal => ListNumbering::Decimal,
        layout::ListNumbering::LowerLetter => ListNumbering::LowerAlpha,
        layout::ListNumbering::UpperLetter => ListNumbering::UpperAlpha,
        layout::ListNumbering::LowerRoman => ListNumbering::LowerRoman,
        layout::ListNumbering::UpperRoman => ListNumbering::UpperRoman,
    }
}

const fn struct_role(kind: &TagKind) -> StructRole {
    match kind {
        TagKind::Paragraph => StructRole::P,
        TagKind::Heading(HeadingLevel::One) => StructRole::H1,
        TagKind::Heading(HeadingLevel::Two) => StructRole::H2,
        TagKind::Heading(HeadingLevel::Three) => StructRole::H3,
        TagKind::Heading(HeadingLevel::Four) => StructRole::H4,
        TagKind::Heading(HeadingLevel::Five) => StructRole::H5,
        TagKind::Heading(HeadingLevel::Six) => StructRole::H6,
        TagKind::Figure { .. } => StructRole::Figure,
        TagKind::Link => StructRole::Link,
        TagKind::List(_) => StructRole::L,
        TagKind::ListItem => StructRole::LI,
        TagKind::ListLabel => StructRole::Lbl,
        TagKind::ListBody => StructRole::LBody,
        TagKind::Table => StructRole::Table,
        TagKind::TableHeader => StructRole::THead,
        TagKind::TableBody => StructRole::TBody,
        TagKind::TableRow => StructRole::TR,
        TagKind::TableCell { names: Some(_), .. } => StructRole::TH,
        TagKind::TableCell { names: None, .. } => StructRole::TD,
    }
}

fn as_number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
