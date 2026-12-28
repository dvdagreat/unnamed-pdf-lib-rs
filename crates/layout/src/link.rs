//! Checks where links and page numbers lead before anything is laid out.

use std::collections::HashSet;

use document::{Component, Document, Link, SpanContent};

use crate::problem::{ProblemKind, Problems};
use crate::visit::{Part, visit_parts};

/// Schemes that run code or open local files.
const UNSAFE_SCHEMES: [&str; 4] = ["javascript", "vbscript", "data", "file"];

/// The components that links can lead to.
#[derive(Default)]
pub(crate) struct LinkTargets<'a> {
    linked: HashSet<&'a str>,
    /// Those whose page number is shown somewhere.
    numbered: HashSet<&'a str>,
}

#[derive(Clone, Copy)]
enum Mention<'a> {
    Link(&'a Link),
    PageOf(&'a str),
}

impl<'a> LinkTargets<'a> {
    /// Looks through the whole document and reports links that cannot work.
    pub(crate) fn find(document: &'a Document, problems: &mut Problems) -> Self {
        let mut ids = HashSet::new();
        let mut mentions = Vec::new();
        for component in top_level(document) {
            visit_parts(component, None, &mut |element, part| match part {
                Part::Box(style) => {
                    ids.extend(style.id.as_deref());
                    let link = style.link.as_deref().map(Mention::Link);
                    mentions.extend(link.map(|link| (element, link)));
                }
                Part::Text(text) => {
                    let mentioned = text.spans.iter().flat_map(|span| {
                        let link = span.link.as_deref().map(Mention::Link);
                        link.into_iter().chain(number_of(&span.content))
                    });
                    mentions.extend(mentioned.map(|mention| (element, mention)));
                }
            });
        }

        let mut targets = Self::default();
        for (element, mention) in mentions {
            let (id, wanted) = match mention {
                Mention::Link(Link::Element(id)) => (id.as_str(), &mut targets.linked),
                Mention::PageOf(id) => (id, &mut targets.numbered),
                Mention::Link(Link::Url(url)) => {
                    if !is_safe(url) {
                        problems.add(element, ProblemKind::UnsafeLink { url: url.clone() });
                    }
                    continue;
                }
            };
            if ids.contains(id) {
                wanted.insert(id);
            } else {
                problems.add(
                    element,
                    ProblemKind::UnknownLinkTarget { id: id.to_owned() },
                );
            }
        }
        targets
    }

    /// Whether a click on the link can lead somewhere.
    pub(crate) fn can_open(&self, link: &Link) -> bool {
        match link {
            Link::Url(url) => is_safe(url),
            Link::Element(id) => self.linked.contains(id.as_str()),
        }
    }

    pub(crate) fn is_linked(&self, id: &str) -> bool {
        self.linked.contains(id)
    }

    /// Whether text shows the page of this component.
    pub(crate) fn is_numbered(&self, id: &str) -> bool {
        self.numbered.contains(id)
    }
}

fn number_of(content: &SpanContent) -> Option<Mention<'_>> {
    match content {
        SpanContent::PageOf(id) => Some(Mention::PageOf(id)),
        SpanContent::Text(_) | SpanContent::PageNumber | SpanContent::PageCount => None,
    }
}

fn top_level(document: &Document) -> impl Iterator<Item = &Component> {
    let sections = document.sections.iter().flat_map(|section| {
        let layers = section.layers.iter().flat_map(|layer| &layer.children);
        let repeated = section.header.iter().chain(&section.footer);
        section.children.iter().chain(layers).chain(repeated)
    });
    let watermark = document.watermark.iter();
    sections.chain(watermark.flat_map(|watermark| &watermark.children))
}

/// Viewers ignore spaces and control characters, so they cannot hide a scheme.
fn is_safe(url: &str) -> bool {
    let is_visible = |character: &char| !character.is_control() && !character.is_whitespace();
    let start: String = url
        .chars()
        .filter(is_visible)
        .take_while(|&character| character != ':')
        .collect();
    let is_empty = url.trim().is_empty();
    !is_empty && !UNSAFE_SCHEMES.contains(&start.to_ascii_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::is_safe;

    #[test]
    fn web_addresses_and_app_links_are_safe() {
        for url in [
            "https://example.com",
            "mailto:me@example.com",
            "tel:+123",
            "app://open",
            "example.com/data",
        ] {
            assert!(is_safe(url), "{url}");
        }
    }

    #[test]
    fn links_that_run_code_or_open_files_are_not() {
        for url in [
            "javascript:alert(1)",
            " JavaScript:alert(1)",
            "java\nscript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
            " ",
        ] {
            assert!(!is_safe(url), "{url}");
        }
    }
}
