//! Writes the tag tree, which tells screen readers what the content means.

use std::collections::HashMap;

use document::HeadingLevel;
use layout::{CellNames, Tag, TagId, TagKind, Tags};
use pdf_writer::types::{StructRole, TableHeaderScope};
use pdf_writer::writers::{StructElement, StructTreeRoot};
use pdf_writer::{Finish, Pdf, Rect, Ref, TextStr};

/// Links the content of the pages to the tags of the document.
pub(crate) struct TagWriter<'a> {
    tags: &'a Tags,
    /// Where the content of each tag is drawn.
    parts: HashMap<TagId, Vec<TagPart>>,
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
            parts: HashMap::new(),
            pages: Vec::new(),
        }
    }

    pub(crate) fn role(&self, id: TagId) -> StructRole {
        struct_role(&self.tags[id].kind)
    }

    /// Adds the content of one page and returns the number that the page refers to it by.
    pub(crate) fn add_page(&mut self, page: Ref, content: Vec<DrawnTag>) -> i32 {
        for (marker, drawn) in (0..).zip(&content) {
            self.parts.entry(drawn.tag).or_default().push(TagPart {
                page,
                marker,
                area: drawn.area,
            });
        }
        self.pages
            .push(content.into_iter().map(|drawn| drawn.tag).collect());
        as_number(self.pages.len() - 1)
    }

    pub(crate) fn write(&self, pdf: &mut Pdf, tree: Ref, document: Ref, next: &mut Ref) {
        let (ids, children) = self.used_tags(next);
        let page_lists: Vec<Ref> = self
            .pages
            .iter()
            .map(|content| {
                let list = next.bump();
                let elements = content.iter().filter_map(|tag| ids.get(tag));
                pdf.indirect(list).array().items(elements);
                list
            })
            .collect();
        write_root(pdf, tree, document, &page_lists);

        let mut element = pdf.struct_element(document);
        element.kind(StructRole::Document).parent(tree);
        let mut top_level = element.children();
        for tag in children.get(&None).into_iter().flatten() {
            top_level.struct_element(ids[tag]);
        }
        top_level.finish();
        element.finish();

        for (id, tag) in self.tags.iter() {
            let Some(&reference) = ids.get(&id) else {
                continue;
            };
            let parent = tag.parent.map_or(document, |parent| ids[&parent]);
            let mut element = pdf.struct_element(reference);
            element.kind(struct_role(&tag.kind)).parent(parent);
            write_attributes(&mut element, &tag.kind);
            self.write_figure(&mut element, id, &tag.kind);
            let mut inside = element.children();
            for part in self.parts.get(&id).into_iter().flatten() {
                inside
                    .marked_content_ref()
                    .page(part.page)
                    .marked_content_id(part.marker);
            }
            for child in children.get(&Some(id)).into_iter().flatten() {
                inside.struct_element(ids[child]);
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
        let first = self.parts.get(&id).and_then(|parts| parts.first());
        if let Some(area) = first.and_then(|part| part.area) {
            element.attributes().push().layout().bbox(area);
        }
    }

    /// Numbers the tags that have content and lists the children of each.
    fn used_tags(&self, next: &mut Ref) -> (HashMap<TagId, Ref>, Children) {
        let mut is_used: HashMap<TagId, bool> = HashMap::new();
        for (id, tag) in self.tags.iter().rev() {
            let used = is_used.get(&id).copied().unwrap_or(false)
                || self.parts.contains_key(&id)
                || is_needed_when_empty(tag);
            is_used.insert(id, used);
            if let Some(parent) = tag.parent.filter(|_| used) {
                is_used.insert(parent, true);
            }
        }

        let mut ids = HashMap::new();
        let mut children = Children::new();
        for (id, tag) in self.tags.iter().filter(|(id, _)| is_used[id]) {
            ids.insert(id, next.bump());
            children.entry(tag.parent).or_default().push(id);
        }
        (ids, children)
    }
}

/// The children of each tag. Those without a parent belong to the document.
type Children = HashMap<Option<TagId>, Vec<TagId>>;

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
