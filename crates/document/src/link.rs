use std::fmt;

/// Where a click leads.
///
/// Text that starts with `#` names a component by its id. Other text is a web
/// address: `"#terms".into()` or `"https://example.com".into()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Url(String),
    /// The id of a component in the same document.
    Element(String),
}

impl From<&str> for Link {
    fn from(target: &str) -> Self {
        match target.strip_prefix('#') {
            Some(id) => Self::Element(id.to_owned()),
            None => Self::Url(target.to_owned()),
        }
    }
}

impl From<String> for Link {
    fn from(target: String) -> Self {
        target.as_str().into()
    }
}

impl fmt::Display for Link {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url(url) => formatter.write_str(url),
            Self::Element(id) => write!(formatter, "#{id}"),
        }
    }
}
