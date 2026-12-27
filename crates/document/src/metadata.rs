/// Facts about the document that viewers and screen readers use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Vec<String>,
    /// A language tag such as `en`, `hi` or `pt-BR`.
    pub language: Option<String>,
}
