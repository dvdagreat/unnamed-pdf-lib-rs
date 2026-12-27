use crate::{Component, Document, HeadingLevel, Metadata};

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
            .chain(check_heading_levels(self))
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

fn check_heading_levels(document: &Document) -> Vec<AccessibilityWarning> {
    let mut levels = Vec::new();
    for section in &document.sections {
        collect_heading_levels(&section.children, &mut levels);
        for layer in &section.layers {
            collect_heading_levels(&layer.children, &mut levels);
        }
    }

    let previous = std::iter::once(None).chain(levels.iter().copied().map(Some));
    previous
        .zip(&levels)
        .filter(|&(previous, &level)| level as u8 > previous.map_or(0, |level| level as u8) + 1)
        .map(|(previous, &level)| AccessibilityWarning::SkippedHeadingLevel { previous, level })
        .collect()
}

fn collect_heading_levels(components: &[Component], levels: &mut Vec<HeadingLevel>) {
    for component in components {
        match component {
            Component::Container(container) => {
                collect_heading_levels(&container.children, levels);
            }
            Component::Heading(heading) => levels.push(heading.level),
            Component::Paragraph(_) => {}
            Component::Table(table) => {
                for cell in table
                    .header
                    .iter()
                    .chain(&table.rows)
                    .flat_map(|row| &row.cells)
                {
                    collect_heading_levels(&cell.content.children, levels);
                }
            }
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
