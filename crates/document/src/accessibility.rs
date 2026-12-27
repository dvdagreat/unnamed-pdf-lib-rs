use crate::{Component, Description, Document, HeadingLevel, Metadata, Picture};

/// A detail that PDF/UA-1 needs and the document does not have.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AccessibilityWarning {
    #[error("the document has no title")]
    MissingTitle,

    #[error("the document has no language")]
    MissingLanguage,

    #[error("`{0}` is not a language tag, expected a form such as `en` or `pt-BR`")]
    InvalidLanguage(String),

    #[error("a level {} heading follows {}, so a level is skipped", *.level as u8, describe_previous(*.previous))]
    SkippedHeadingLevel {
        previous: Option<HeadingLevel>,
        level: HeadingLevel,
    },

    #[error("{} has no description", describe_image(.id.as_deref()))]
    MissingDescription { id: Option<String> },
}

fn describe_image(id: Option<&str>) -> String {
    id.map_or("an image".to_owned(), |id| format!("the image `{id}`"))
}

fn describe_previous(level: Option<HeadingLevel>) -> String {
    match level {
        Some(level) => format!("a level {} heading", level as u8),
        None => "no other heading".to_owned(),
    }
}

impl Document {
    pub fn accessibility_warnings(&self) -> Vec<AccessibilityWarning> {
        [check_title(&self.metadata), check_language(&self.metadata)]
            .into_iter()
            .flatten()
            .chain(check_content(self))
            .collect()
    }
}

fn check_title(metadata: &Metadata) -> Option<AccessibilityWarning> {
    is_blank(metadata.title.as_deref()).then_some(AccessibilityWarning::MissingTitle)
}

fn check_language(metadata: &Metadata) -> Option<AccessibilityWarning> {
    match metadata.language.as_deref() {
        language if is_blank(language) => Some(AccessibilityWarning::MissingLanguage),
        Some(tag) if !is_language_tag(tag) => {
            Some(AccessibilityWarning::InvalidLanguage(tag.to_owned()))
        }
        _ => None,
    }
}

fn check_content(document: &Document) -> Vec<AccessibilityWarning> {
    let mut check = ContentCheck::default();
    for section in &document.sections {
        check.visit(&section.children);
        for layer in &section.layers {
            check.visit(&layer.children);
        }
    }
    check.warnings
}

/// Walks through the components in reading order.
#[derive(Default)]
struct ContentCheck {
    previous_level: Option<HeadingLevel>,
    warnings: Vec<AccessibilityWarning>,
}

impl ContentCheck {
    fn visit(&mut self, components: &[Component]) {
        for component in components {
            match component {
                Component::Container(container) => self.visit(&container.children),
                Component::Heading(heading) => self.check_level(heading.level),
                Component::Paragraph(_) => {}
                Component::Picture(picture) => self.check_description(picture),
                Component::Table(table) => {
                    let rows = table.header.iter().chain(&table.rows);
                    for cell in rows.flat_map(|row| &row.cells) {
                        self.visit(&cell.content.children);
                    }
                }
            }
        }
    }

    fn check_level(&mut self, level: HeadingLevel) {
        let previous = self.previous_level.replace(level);
        if level as u8 > previous.map_or(0, |level| level as u8) + 1 {
            self.warnings
                .push(AccessibilityWarning::SkippedHeadingLevel { previous, level });
        }
    }

    fn check_description(&mut self, picture: &Picture) {
        let is_missing = match &picture.description {
            Description::Missing => true,
            Description::Text(text) => is_blank(Some(text)),
            Description::Decorative => false,
        };
        if is_missing {
            self.warnings
                .push(AccessibilityWarning::MissingDescription {
                    id: picture.style.id.clone(),
                });
        }
    }
}

fn is_blank(text: Option<&str>) -> bool {
    text.is_none_or(|text| text.trim().is_empty())
}

/// Checks the shape of a BCP 47 tag, not whether the language exists.
fn is_language_tag(tag: &str) -> bool {
    let is_subtag = |part: &str| {
        (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
    };
    let mut parts = tag.split('-');
    let has_language = parts.next().is_some_and(|language| {
        (2..=8).contains(&language.len()) && language.bytes().all(|byte| byte.is_ascii_alphabetic())
    });
    has_language && parts.all(is_subtag)
}
