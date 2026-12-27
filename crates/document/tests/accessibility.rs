use document::{AccessibilityWarning, Document};

fn warnings_for_language(language: &str) -> Vec<AccessibilityWarning> {
    Document::new()
        .title("Report")
        .language(language)
        .accessibility_warnings()
}

#[test]
fn valid_language_tags_pass() {
    for tag in ["en", "hi", "pt-BR", "zh-Hant-TW", "de-CH-1996"] {
        assert_eq!(warnings_for_language(tag), [], "{tag}");
    }
}

#[test]
fn malformed_language_tags_are_reported() {
    for tag in ["e", "english us", "en_US", "en-", "12", "en-toolongtag"] {
        assert_eq!(
            warnings_for_language(tag),
            [AccessibilityWarning::InvalidLanguage(tag.to_owned())]
        );
    }
}

#[test]
fn blank_text_counts_as_missing() {
    let document = Document::new().title("  ").language("");
    assert_eq!(
        document.accessibility_warnings(),
        [
            AccessibilityWarning::MissingTitle,
            AccessibilityWarning::MissingLanguage
        ]
    );
}
