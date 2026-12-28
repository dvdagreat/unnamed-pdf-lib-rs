//! Numbers of pages that text shows and that are only known after the layout.

use std::collections::BTreeMap;

use document::{Component, SpanContent};

use crate::link::LinkTargets;
use crate::page::SectionPages;
use crate::visit::{Part, visit_parts};

/// Most documents that refer to their pages have between 10 and 99 of them.
const FIRST_GUESS: usize = 88;

/// Numbers of this length are assumed when headers and footers are measured, so
/// that the area for content does not depend on the number of pages.
pub(crate) const PLACEHOLDER: usize = 8888;

pub(crate) static PLACEHOLDERS: Numbering = Numbering {
    starts: BTreeMap::new(),
    count: PLACEHOLDER,
    is_complete: false,
};

/// The numbers of the pages on which components start, as far as text shows them.
pub(crate) struct Numbering {
    starts: BTreeMap<String, usize>,
    count: usize,
    /// Whether all sections are counted. Until then, missing numbers are guessed.
    is_complete: bool,
}

impl Numbering {
    /// The watermark starts on the first page. Nothing else is known yet.
    pub(crate) fn new(watermark: &[Component], links: &LinkTargets<'_>) -> Self {
        let mut starts = PageStarts::default();
        starts.add_repeated(watermark, links);
        let mut numbering = Self {
            starts: BTreeMap::new(),
            count: 0,
            is_complete: false,
        };
        numbering.add_starts(&starts);
        numbering
    }

    /// Adds the section that follows the ones before.
    pub(crate) fn add_section(&mut self, section: &SectionPages<'_>) {
        self.add_starts(&section.starts);
        self.count += section.pages.len();
    }

    /// If an id is used twice, the first page counts, as for links.
    fn add_starts(&mut self, starts: &PageStarts) {
        for (id, page) in &starts.0 {
            let number = self.count + page + 1;
            self.starts.entry(id.clone()).or_insert(number);
        }
    }

    pub(crate) fn complete(self) -> Self {
        Self {
            is_complete: true,
            ..self
        }
    }

    pub(crate) fn page_of(&self, id: &str) -> usize {
        self.starts.get(id).copied().unwrap_or_else(|| self.guess())
    }

    pub(crate) fn page_count(&self) -> usize {
        if self.is_complete {
            self.count
        } else {
            self.guess()
        }
    }

    fn guess(&self) -> usize {
        self.count.max(FIRST_GUESS)
    }
}

/// The page of a section on which components start, counted from zero.
#[derive(Default)]
pub(crate) struct PageStarts(BTreeMap<String, usize>);

impl PageStarts {
    pub(crate) fn add(&mut self, id: &str, page: usize) {
        if let Some(first) = self.0.get_mut(id) {
            *first = page.min(*first);
        } else {
            self.0.insert(id.to_owned(), page);
        }
    }

    /// Adds components that are on every page.
    pub(crate) fn add_repeated<'a>(
        &mut self,
        components: impl IntoIterator<Item = &'a Component>,
        links: &LinkTargets<'_>,
    ) {
        for component in components {
            visit_parts(component, None, &mut |_, part| {
                if let Part::Box(style) = part
                    && let Some(id) = style.id.as_deref().filter(|id| links.is_numbered(id))
                {
                    self.add(id, 0);
                }
            });
        }
    }

    pub(crate) fn merge(&mut self, others: Self) {
        for (id, page) in others.0 {
            self.add(&id, page);
        }
    }

    /// An empty component at the very end of a page does not start another one.
    pub(crate) fn limit_to(&mut self, page_count: usize) {
        for page in self.0.values_mut() {
            *page = (*page).min(page_count.saturating_sub(1));
        }
    }
}

/// A number in the content that the layout itself decides.
pub(crate) struct Reference<'a> {
    /// The id of the component with the number, or of the nearest one around it.
    pub(crate) element: Option<&'a str>,
    target: Target<'a>,
}

#[derive(Clone, Copy)]
enum Target<'a> {
    PageOf(&'a str),
    PageCount,
}

impl Reference<'_> {
    pub(crate) fn number_in(&self, numbering: &Numbering) -> usize {
        match self.target {
            Target::PageOf(id) => numbering.page_of(id),
            Target::PageCount => numbering.page_count(),
        }
    }
}

/// Finds the numbers in components. Those of unknown components never change.
pub(crate) fn find_references<'a>(
    components: impl IntoIterator<Item = &'a Component>,
    links: &LinkTargets<'_>,
) -> Vec<Reference<'a>> {
    let mut references = Vec::new();
    for component in components {
        visit_parts(component, None, &mut |element, part| {
            let Part::Text(text) = part else { return };
            let targets = text.spans.iter().filter_map(|span| match &span.content {
                SpanContent::PageOf(id) if links.is_numbered(id) => Some(Target::PageOf(id)),
                SpanContent::PageCount => Some(Target::PageCount),
                _ => None,
            });
            references.extend(targets.map(|target| Reference { element, target }));
        });
    }
    references
}
