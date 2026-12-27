//! Checks where links lead before anything is laid out.

use std::collections::HashSet;

use document::{Component, Document, Link, TextBlock};

use crate::problem::{ProblemKind, Problems};

/// Schemes that run code or open local files.
const UNSAFE_SCHEMES: [&str; 4] = ["javascript", "vbscript", "data", "file"];

/// The components that links can lead to.
#[derive(Default)]
pub(crate) struct LinkTargets<'a> {
    ids: HashSet<&'a str>,
    linked: HashSet<&'a str>,
}

impl<'a> LinkTargets<'a> {
    /// Looks through the whole document and reports links that cannot work.
    pub(crate) fn find(document: &'a Document, problems: &mut Problems) -> Self {
        let mut targets = Self::default();
        let mut links = Vec::new();
        for component in top_level(document) {
            targets.visit(component, None, &mut links);
        }
        for (element, link) in links {
            match link {
                Link::Element(id) if targets.ids.contains(id.as_str()) => {
                    targets.linked.insert(id);
                }
                Link::Element(id) => {
                    problems.add(element, ProblemKind::UnknownLinkTarget { id: id.clone() });
                }
                Link::Url(url) if !is_safe(url) => {
                    problems.add(element, ProblemKind::UnsafeLink { url: url.clone() });
                }
                Link::Url(_) => {}
            }
        }
        targets
    }

    fn visit(
        &mut self,
        component: &'a Component,
        around: Option<&'a str>,
        links: &mut Vec<(Option<&'a str>, &'a Link)>,
    ) {
        let style = component.box_style();
        let element = style.id.as_deref().or(around);
        self.ids.extend(style.id.as_deref());
        links.extend(style.link.as_deref().map(|link| (element, link)));
        let mut in_text = |text: &'a TextBlock| {
            let spans = text.spans.iter().filter_map(|span| span.link.as_deref());
            links.extend(spans.map(|link| (element, link)));
        };
        match component {
            Component::Heading(heading) => in_text(&heading.content),
            Component::Paragraph(paragraph) => in_text(&paragraph.content),
            _ => {}
        }
        for child in component.children() {
            self.visit(child, element, links);
        }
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
