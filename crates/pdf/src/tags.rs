//! Writes the tag tree, which tells screen readers what each text is.

use std::collections::HashMap;

use document::HeadingLevel;
use layout::TextRole;
use pdf_writer::types::StructRole;
use pdf_writer::writers::StructTreeRoot;
use pdf_writer::{Finish, Pdf, Ref};

/// Links the text on the pages to its tags.
#[derive(Default)]
pub(crate) struct Tags {
    elements: Vec<TextElement>,
    /// The position in `elements` of each text.
    known: HashMap<usize, usize>,
    pages: Vec<Vec<Ref>>,
}

/// A text or a part of one that is drawn on a page.
#[derive(Clone, Copy)]
pub(crate) struct TextTag {
    /// The same for all parts of a text.
    pub(crate) text: usize,
    pub(crate) role: StructRole,
}

struct TextElement {
    id: Ref,
    role: StructRole,
    parts: Vec<TextPart>,
}

struct TextPart {
    page: Ref,
    /// Number of the part on its page.
    marker: i32,
}

impl Tags {
    /// Adds the texts of one page and returns the number that the page refers to them by.
    pub(crate) fn add_page(&mut self, page: Ref, texts: &[TextTag], next: &mut Ref) -> i32 {
        let ids = texts
            .iter()
            .zip(0..)
            .map(|(tag, marker)| {
                let index = *self.known.entry(tag.text).or_insert(self.elements.len());
                if index == self.elements.len() {
                    self.elements.push(TextElement {
                        id: next.bump(),
                        role: tag.role,
                        parts: Vec::new(),
                    });
                }
                let element = &mut self.elements[index];
                element.parts.push(TextPart { page, marker });
                element.id
            })
            .collect();
        self.pages.push(ids);
        as_number(self.pages.len() - 1)
    }

    pub(crate) fn write(&self, pdf: &mut Pdf, tree: Ref, document: Ref, next: &mut Ref) {
        let page_lists: Vec<Ref> = self
            .pages
            .iter()
            .map(|ids| {
                let list = next.bump();
                pdf.indirect(list).array().items(ids);
                list
            })
            .collect();

        let mut root = pdf.indirect(tree).start::<StructTreeRoot>();
        root.child(document)
            .parent_tree_next_key(as_number(page_lists.len()));
        let mut parents = root.parent_tree();
        let mut numbers = parents.nums();
        for (page, &list) in (0..).zip(&page_lists) {
            numbers.insert(page, list);
        }
        numbers.finish();
        parents.finish();
        root.finish();

        let mut element = pdf.struct_element(document);
        element.kind(StructRole::Document).parent(tree);
        let mut children = element.children();
        for element in &self.elements {
            children.struct_element(element.id);
        }
        children.finish();
        element.finish();

        for element in &self.elements {
            let mut tag = pdf.struct_element(element.id);
            tag.kind(element.role).parent(document);
            let mut parts = tag.children();
            for part in &element.parts {
                parts
                    .marked_content_ref()
                    .page(part.page)
                    .marked_content_id(part.marker);
            }
        }
    }
}

/// Returns nothing for text that screen readers skip.
pub(crate) const fn struct_role(role: TextRole) -> Option<StructRole> {
    Some(match role {
        TextRole::Paragraph => StructRole::P,
        TextRole::Heading(HeadingLevel::One) => StructRole::H1,
        TextRole::Heading(HeadingLevel::Two) => StructRole::H2,
        TextRole::Heading(HeadingLevel::Three) => StructRole::H3,
        TextRole::Heading(HeadingLevel::Four) => StructRole::H4,
        TextRole::Heading(HeadingLevel::Five) => StructRole::H5,
        TextRole::Heading(HeadingLevel::Six) => StructRole::H6,
        TextRole::Decoration => return None,
    })
}

fn as_number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
