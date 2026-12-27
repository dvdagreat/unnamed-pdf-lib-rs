use crate::{Document, Metadata};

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
}

impl Document {
    pub fn accessibility_warnings(&self) -> Vec<AccessibilityWarning> {
        [check_title(&self.metadata), check_language(&self.metadata)]
            .into_iter()
            .flatten()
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
