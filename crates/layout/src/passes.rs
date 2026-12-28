//! Repeats the layout until the page numbers in the content are right.
//!
//! A number can change how much room its text needs, and so the pages. Sections
//! without such numbers are laid out once.

use document::{Document, Section};

use crate::LayoutError;
use crate::numbering::{Numbering, Reference, find_references};
use crate::page::{SectionPages, layout_section};
use crate::problem::{ProblemKind, Problems};
use crate::tags::Tags;
use crate::text_block::TextContext;
use crate::tree::Findings;

/// Some documents never settle, such as one in which a wider number moves its
/// target to a page with a narrower number.
const MOST_PASSES: usize = 5;

/// A section with everything that its latest layout found.
pub(crate) struct LaidOutSection<'a> {
    section: &'a Section,
    references: Vec<Reference<'a>>,
    /// The number that each reference shows.
    shown: Vec<usize>,
    pub(crate) pages: SectionPages<'a>,
    pub(crate) tags: Tags,
    pub(crate) problems: Problems,
}

pub(crate) fn layout_sections<'a>(
    document: &'a Document,
    context: TextContext<'_>,
) -> Result<(Vec<LaidOutSection<'a>>, Numbering), LayoutError> {
    let mut known = start_numbering(document, context);
    let mut sections = Vec::with_capacity(document.sections.len());
    let mut tag_count = 0;
    for section in &document.sections {
        let laid_out = LaidOutSection::new(section, &known, context, tag_count)?;
        tag_count += laid_out.tags.len();
        known.add_section(&laid_out.pages);
        sections.push(laid_out);
    }

    let mut numbering = known.complete();
    for _ in 1..MOST_PASSES {
        let mut is_settled = true;
        for section in &mut sections {
            if !section.shows_right_numbers(&numbering) {
                section.repeat(&numbering, context)?;
                is_settled = false;
            }
        }
        if is_settled {
            break;
        }
        numbering = number_pages(document, &sections, context);
    }
    for section in &mut sections {
        section.report_wrong_numbers(&numbering);
    }
    Ok((sections, numbering))
}

/// What is known before the first section is laid out.
fn start_numbering(document: &Document, context: TextContext<'_>) -> Numbering {
    let watermark = document.watermark.as_ref();
    let components = watermark.map_or(&[][..], |watermark| &watermark.children);
    Numbering::new(components, context.links)
}

fn number_pages(
    document: &Document,
    sections: &[LaidOutSection<'_>],
    context: TextContext<'_>,
) -> Numbering {
    let mut numbering = start_numbering(document, context);
    for section in sections {
        numbering.add_section(&section.pages);
    }
    numbering.complete()
}

impl<'a> LaidOutSection<'a> {
    fn new(
        section: &'a Section,
        numbering: &Numbering,
        context: TextContext<'_>,
        first_tag: usize,
    ) -> Result<Self, LayoutError> {
        let layers = section.layers.iter().flat_map(|layer| &layer.children);
        let content = section.children.iter().chain(layers);
        let references = find_references(content, context.links);
        let mut problems = Problems::default();
        let mut tags = Tags::starting_at(first_tag);
        let context = TextContext {
            numbering,
            ..context
        };
        let mut findings = Findings::new(&mut problems, &mut tags);
        let pages = layout_section(section, context, &mut findings)?;
        Ok(Self {
            section,
            shown: numbers_in(&references, numbering),
            references,
            pages,
            tags,
            problems,
        })
    }

    /// The number of tags does not depend on page numbers, so those of other
    /// sections stay valid.
    fn repeat(
        &mut self,
        numbering: &Numbering,
        context: TextContext<'_>,
    ) -> Result<(), LayoutError> {
        // Frees the old pages before the new ones need memory.
        self.pages.pages = Vec::new();
        let first_tag = std::mem::take(&mut self.tags).first();
        *self = Self::new(self.section, numbering, context, first_tag)?;
        Ok(())
    }

    fn shows_right_numbers(&self, numbering: &Numbering) -> bool {
        self.shown == numbers_in(&self.references, numbering)
    }

    fn report_wrong_numbers(&mut self, numbering: &Numbering) {
        for (reference, &shown) in self.references.iter().zip(&self.shown) {
            let actual = reference.number_in(numbering);
            if shown != actual {
                let kind = ProblemKind::WrongPageNumber { shown, actual };
                self.problems.add(reference.element, kind);
            }
        }
    }
}

fn numbers_in(references: &[Reference<'_>], numbering: &Numbering) -> Vec<usize> {
    references
        .iter()
        .map(|reference| reference.number_in(numbering))
        .collect()
}
