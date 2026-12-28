use document::DataProblem;
use text::{FontStyle, TextProblem};

/// Something that does not fit or cannot be shown as the document asks.
///
/// The PDF is still written. The best use is to check a design before it is
/// filled with real data.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("{}{kind}", describe_element(.element.as_deref()))]
pub struct ContentProblem {
    /// The id of the component, or of the nearest one around it that has an id.
    pub element: Option<String>,
    pub kind: ProblemKind,
}

/// Lengths are in points.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ProblemKind {
    #[error("the content is {excess:.1} pt taller than its box")]
    TooTall { excess: f32 },

    #[error("the content is {excess:.1} pt wider than its box")]
    TooWide { excess: f32 },

    #[error("the component reaches {excess:.1} pt past the end of the page")]
    PastPageEnd { excess: f32 },

    #[error("the header or footer is so tall that it covers the content")]
    CoversContent,

    #[error("the document has no image with the name `{name}`")]
    MissingImage { name: String },

    #[error("the text is too long for a QR code, so it is left out")]
    QrCodeTextTooLong,

    /// For links and for the page numbers of components.
    #[error("the link or page number refers to `#{id}`, but no component has this id")]
    UnknownLinkTarget { id: String },

    #[error("the link `{url}` is empty or could run code or open local files, so it is left out")]
    UnsafeLink { url: String },

    /// The number changes the layout, and no number stays right.
    #[error("the page number {shown} should be {actual}, but showing that moves the content again")]
    WrongPageNumber { shown: usize, actual: usize },

    #[error("no font has the character `{character}`, so a replacement is shown")]
    MissingCharacter { character: String },

    #[error("`{family}` has no {style} font, so another style is shown")]
    MissingStyle { family: String, style: FontStyle },

    #[error(transparent)]
    Data(#[from] DataProblem),
}

fn describe_element(element: Option<&str>) -> String {
    element.map_or(String::new(), |id| format!("`{id}`: "))
}

impl From<TextProblem> for ProblemKind {
    fn from(problem: TextProblem) -> Self {
        match problem {
            TextProblem::MissingCharacter(character) => Self::MissingCharacter { character },
            TextProblem::MissingStyle { family, style } => Self::MissingStyle { family, style },
        }
    }
}

/// Collects problems and drops repetitions, such as those of a header on every page.
#[derive(Default)]
pub(crate) struct Problems(Vec<ContentProblem>);

impl Problems {
    pub(crate) fn add(&mut self, element: Option<&str>, kind: ProblemKind) {
        let problem = ContentProblem {
            element: element.map(str::to_owned),
            kind,
        };
        self.add_new(problem);
    }

    fn add_new(&mut self, problem: ContentProblem) {
        if !self.0.contains(&problem) {
            self.0.push(problem);
        }
    }

    pub(crate) fn append(&mut self, others: Self) {
        if self.0.is_empty() {
            *self = others;
        } else {
            others.0.into_iter().for_each(|other| self.add_new(other));
        }
    }

    pub(crate) fn into_vec(self) -> Vec<ContentProblem> {
        self.0
    }
}
