//! Writes the tag tree, which tells screen readers what the content means.

use document::HeadingLevel;
use layout::{CellNames, Tag, TagId, TagKind, Tags};
use pdf_writer::types::{ListNumbering, StructRole, TableHeaderScope};
use pdf_writer::writers::{StructElement, StructTreeRoot};
use pdf_writer::{Finish, Pdf, Rect, Ref, TextStr};

/// Links the content of the pages to the tags of the document.
pub(crate) struct TagWriter<'a> {
    tags: &'a Tags,
    /// Where the content of each tag is drawn.
    parts: Vec<(TagId, TagPart)>,
    /// The tags on each page, by the number that the page gives them.
    pages: Vec<Vec<TagId>>,
}

struct TagPart {
    page: Ref,
    /// Number of the part on its page.
    marker: i32,
    area: Option<Rect>,
}

/// A tag whose content is on a page.
pub(crate) struct DrawnTag {
    pub(crate) tag: TagId,
    /// Where an image is.
    pub(crate) area: Option<Rect>,
}

impl<'a> TagWriter<'a> {
    pub(crate) fn new(tags: &'a Tags) -> Self {
        Self {
            tags,
            parts: Vec::new(),
            pages: Vec::new(),
        }
    }

    pub(crate) fn role(&self, id: TagId) -> StructRole {
        struct_role(&self.tags[id].kind)
    }

    /// Adds the content of one page and returns the number that the page refers to it by.
    pub(crate) fn add_page(&mut self, page: Ref, content: Vec<DrawnTag>) -> i32 {
        for (marker, drawn) in (0..).zip(&content) {
            let part = TagPart {
                page,
                marker,
                area: drawn.area,
            };
            self.parts.push((drawn.tag, part));
        }
        self.pages
            .push(content.into_iter().map(|drawn| drawn.tag).collect());
        as_number(self.pages.len() - 1)
    }

    pub(crate) fn write(mut self, pdf: &mut Pdf, tree: Ref, document: Ref, next: &mut Ref) {
        self.parts.sort_by_key(|&(tag, _)| tag);
        let (ids, children) = self.used_tags(next);
        let page_lists: Vec<Ref> = self
            .pages
            .iter()
            .map(|content| {
                let list = next.bump();
                let elements = content.iter().filter_map(|tag| ids[tag.index()]);
                pdf.indirect(list).array().items(elements);
                list
            })
            .collect();
        write_root(pdf, tree, document, &page_lists);

        let mut element = pdf.struct_element(document);
        element.kind(StructRole::Document).parent(tree);
        let mut top_level = element.children();
        for (_, child) in entries_of(&children, None) {
            top_level.struct_element(*child);
        }
        top_level.finish();
        element.finish();

        for (id, tag) in self.tags.iter() {
            let Some(reference) = ids[id.index()] else {
                continue;
            };
            let parent = tag.parent.and_then(|parent| ids[parent.index()]);
            let mut element = pdf.struct_element(reference);
            element
                .kind(struct_role(&tag.kind))
                .parent(parent.unwrap_or(document));
            write_attributes(&mut element, &tag.kind);
            self.write_figure(&mut element, id, &tag.kind);
            let mut inside = element.children();
            for (_, part) in entries_of(&self.parts, id) {
                inside
                    .marked_content_ref()
                    .page(part.page)
                    .marked_content_id(part.marker);
            }
            for (_, child) in entries_of(&children, Some(id)) {
                inside.struct_element(*child);
            }
        }
    }

    fn write_figure(&self, element: &mut StructElement<'_>, id: TagId, kind: &TagKind) {
        let TagKind::Figure { description } = kind else {
            return;
        };
        if let Some(description) = description {
            element.alt(TextStr(description));
        }
        let first = entries_of(&self.parts, id).first();
        if let Some(area) = first.and_then(|(_, part)| part.area) {
            element.attributes().push().layout().bbox(area);
        }
    }

    /// Numbers the tags that have content and lists the children of each.
    fn used_tags(&self, next: &mut Ref) -> (Vec<Option<Ref>>, Vec<Child>) {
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
            children.push((tag.parent, reference));
        }
        children.sort_by_key(|&(parent, _)| parent);
        (ids, children)
    }
}

/// A tag and the one it belongs to. Tags without a parent belong to the document.
type Child = (Option<TagId>, Ref);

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

fn write_root(pdf: &mut Pdf, tree: Ref, document: Ref, page_lists: &[Ref]) {
    let mut root = pdf.indirect(tree).start::<StructTreeRoot>();
    root.child(document)
        .parent_tree_next_key(as_number(page_lists.len()));
    let mut parents = root.parent_tree();
    let mut numbers = parents.nums();
    for (page, &list) in (0..).zip(page_lists) {
        numbers.insert(page, list);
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
