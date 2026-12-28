//! Designs with places for data, which are filled again and again.

mod data;
mod design;
mod fill;
mod locate;
mod pattern;
mod place;
#[cfg(feature = "schema")]
pub(crate) mod schema;
mod scope;

use ::document as model;
use serde::{Deserialize, Serialize};

use crate::{ReadError, check_version, document, invalid};
use data::Data;
use design::Node;
use fill::Report;
use scope::Scope;

pub(crate) use design::RULES;

/// A design in JSON that becomes a document when it is filled with data.
///
/// It has the format of a document and three additions:
///
/// - `{{customer.name}}` in text shows a value of the data. `{{items.0.name}}`
///   takes the first item of a list. `{{{{` stands for two braces as text.
/// - `"showIf": "customer.vatNumber"` and `"showUnless": "customer.vatNumber"`
///   show something only if a value exists or does not. Null, false, empty
///   text and empty lists and objects count as not existing.
/// - `"repeat": "item in items"` shows something once for each item of a list.
///   Inside, `{{item.name}}` is a value of the item.
///
/// ```
/// let design = r#"{
///     "version": 1,
///     "sections": [{
///         "page": { "size": "A4" },
///         "children": [{ "type": "paragraph", "text": "Dear {{name}}," }]
///     }]
/// }"#;
/// let template = json::Template::read(design)?;
/// for name in ["Asha", "Boris"] {
///     let document = template.fill(&serde_json::json!({ "name": name }))?;
///     assert!(document.data_problems.is_empty());
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    design: Node,
    /// The first section without content. It stands in when no section is shown.
    empty_section: Option<model::Section>,
}

/// Why a template cannot be filled.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the data cannot be used: {0}")]
pub struct FillError(String);

impl From<serde_json::Error> for FillError {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}

impl Template {
    /// Loads a design and checks all of it, so that filling it cannot fail
    /// because of the design.
    pub fn read(text: &str) -> Result<Self, ReadError> {
        check_version(text)?;
        let design = design::read(text)?;
        let empty_section = check(&design, text)?.sections.into_iter().next();
        Ok(Self {
            design,
            empty_section: empty_section.map(|section| model::Section {
                page: section.page,
                ..model::Section::new(section.page.size)
            }),
        })
    }

    /// Puts data into the design. The data can be a struct, a map or a JSON value.
    ///
    /// Text and numbers are shown as they are. A value that the data lacks is
    /// left blank and listed in
    /// [`Document::data_problems`](::document::Document::data_problems), which
    /// rendering reports. Null leaves a place blank on purpose.
    pub fn fill(&self, data: &impl Serialize) -> Result<model::Document, FillError> {
        let text = serde_json::to_string(data)?;
        let report = Report::default();
        // The data can be large, so it is dropped before the conversion.
        let filled = {
            let data = Data::read(&text)?;
            let scope = Scope::new(&data);
            document::Document::deserialize(fill::fill(&self.design, scope, &report))?
        };
        let mut document: model::Document = filled.into();
        document.data_problems = report.into_problems();
        if document.sections.is_empty()
            && let Some(section) = &self.empty_section
        {
            document.sections.push(section.clone());
            document.data_problems.push(model::DataProblem::NoSections);
        }
        Ok(document)
    }
}

/// Reads the design with everything shown once.
fn check(design: &Node, text: &str) -> Result<model::Document, ReadError> {
    let report = Report::default();
    let filled = fill::fill(design, Scope::sample(), &report);
    let document: document::Document =
        serde_path_to_error::deserialize(filled).map_err(|error| {
            let (line, column) = locate::end_of(error.path(), text);
            let path = error.path().to_string();
            match invalid(path, &error.into_inner()) {
                ReadError::Invalid { path, message, .. } => ReadError::Invalid {
                    path,
                    message,
                    line,
                    column,
                },
                other => other,
            }
        })?;
    Ok(document.into())
}
