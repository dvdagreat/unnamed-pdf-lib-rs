//! Loads and saves documents as JSON.
//!
//! The format has its own types, so the Rust types can change without breaking
//! documents that are already saved. `docs/schema` has a JSON schema of it.

mod choice;
mod component;
mod document;
mod style;
mod tagged;
mod value;

use serde::Deserialize;

/// The version of the format that this library reads and writes.
pub const VERSION: u32 = 1;

/// The JSON schema of the format, for editors and other programs.
pub const SCHEMA: &str = include_str!("../../../docs/schema/document-v1.schema.json");

/// Why a document cannot be loaded.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ReadError {
    #[error("line {line}, column {column}{}: {message}", describe_path(.path))]
    Invalid {
        /// Where the problem is, such as `sections[0].children[2].style.width`.
        path: String,
        message: String,
        line: usize,
        column: usize,
    },

    #[error("the document has no version, expected `\"version\": {VERSION}`")]
    MissingVersion,

    #[error("the document has version {0}, but this library knows only version {VERSION}")]
    UnknownVersion(u32),
}

fn describe_path(path: &str) -> String {
    if path == "." {
        String::new()
    } else {
        format!(", at `{path}`")
    }
}

/// Why a document cannot be saved.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum WriteError {
    /// JSON holds only the names of images.
    #[error("a picture has an image without a name, which JSON cannot hold")]
    UnnamedImage,

    #[error("a number is not finite, which JSON cannot hold")]
    InvalidNumber,
}

/// Loads a document.
///
/// Pictures refer to images by name. Add the images to the document with
/// [`Document::image`](::document::Document::image) before it is rendered.
pub fn read(text: &str) -> Result<::document::Document, ReadError> {
    check_version(text)?;
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let document: document::Document = serde_path_to_error::deserialize(&mut deserializer)
        .map_err(|error| {
            let path = error.path().to_string();
            invalid(path, &error.into_inner())
        })?;
    deserializer
        .end()
        .map_err(|error| invalid(".".to_owned(), &error))?;
    Ok(document.into())
}

/// Saves a document as readable JSON. Images are left out, because the format
/// holds only their names.
pub fn write(document: &::document::Document) -> Result<String, WriteError> {
    let document = document::Document::try_from(document)?;
    serde_json::to_string_pretty(&document).map_err(|_| WriteError::InvalidNumber)
}

/// Generates the content of [`SCHEMA`] from the types of the format.
#[cfg(feature = "schema")]
pub fn generate_schema() -> String {
    let schema = schemars::schema_for!(document::Document);
    let mut text = serde_json::to_string_pretty(&schema).unwrap_or_default();
    text.push('\n');
    text
}

fn check_version(text: &str) -> Result<(), ReadError> {
    #[derive(Deserialize)]
    struct OnlyVersion {
        version: Option<u32>,
    }

    let found: OnlyVersion =
        serde_json::from_str(text).map_err(|error| invalid(".".to_owned(), &error))?;
    match found.version {
        None => Err(ReadError::MissingVersion),
        Some(VERSION) => Ok(()),
        Some(version) => Err(ReadError::UnknownVersion(version)),
    }
}

fn invalid(path: String, error: &serde_json::Error) -> ReadError {
    let text = error.to_string();
    let place = format!(" at line {} column {}", error.line(), error.column());
    ReadError::Invalid {
        path,
        message: text.strip_suffix(&place).unwrap_or(&text).to_owned(),
        line: error.line(),
        column: error.column(),
    }
}
