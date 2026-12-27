//! Writes the tag tree, which tells screen readers what each text is.

use document::HeadingLevel;
use layout::TextRole;
use pdf_writer::types::StructRole;
use pdf_writer::writers::StructTreeRoot;
use pdf_writer::{Finish, Pdf, Ref};

/// Links the text on the pages to its tags.
#[derive(Default)]
pub(crate) struct Tags {
    elements: Vec<TextElement>,
    pages: Vec<Vec<Ref>>,
}

struct TextElement {
    id: Ref,
    role: TextRole,
    page: Ref,
    /// Number of the text on its page.
    marker: i32,
}

impl Tags {
    /// Adds the tags of one page and returns the number that the page refers to them by.
    pub(crate) fn add_page(&mut self, page: Ref, roles: &[TextRole], next: &mut Ref) -> i32 {
        let ids = roles
            .iter()
            .zip(0..)
            .map(|(&role, marker)| {
                let id = next.bump();
                self.elements.push(TextElement {
                    id,
                    role,
                    page,
                    marker,
                });
                id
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
            pdf.struct_element(element.id)
                .kind(struct_role(element.role))
                .parent(document)
                .page(element.page)
                .children()
                .marked_content_id(element.marker);
        }
    }
}

pub(crate) const fn struct_role(role: TextRole) -> StructRole {
    match role {
        TextRole::Paragraph => StructRole::P,
        TextRole::Heading(HeadingLevel::One) => StructRole::H1,
        TextRole::Heading(HeadingLevel::Two) => StructRole::H2,
        TextRole::Heading(HeadingLevel::Three) => StructRole::H3,
        TextRole::Heading(HeadingLevel::Four) => StructRole::H4,
        TextRole::Heading(HeadingLevel::Five) => StructRole::H5,
        TextRole::Heading(HeadingLevel::Six) => StructRole::H6,
    }
}

fn as_number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
