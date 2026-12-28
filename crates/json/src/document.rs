use document as model;
use serde::{Deserialize, Serialize};

use crate::component::{Component, from_model, to_model};
use crate::style::{TextLook, changed};
use crate::value::{Distance, Number, Paint, Paper, Sides};
use crate::{VERSION, WriteError};

/// A document in version 1 of the format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Document {
    /// The version of the format.
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 1)))]
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// A language tag such as `en`, `hi` or `pt-BR`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    /// The side on which lines, rows and tables start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reading_direction: Option<ReadingDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keywords: Vec<String>,
    /// The style of all text that does not set its own.
    #[serde(default, skip_serializing_if = "TextLook::is_empty")]
    text_style: TextLook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    watermark: Option<Watermark>,
    /// Shows the headings as an outline beside the pages.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    bookmarks: bool,
    sections: Vec<Section>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
enum ReadingDirection {
    LeftToRight,
    RightToLeft,
}

const fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_true(value: &bool) -> bool {
    *value
}

/// Components in the background of every page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Watermark {
    children: Vec<Component>,
    /// Degrees, clockwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    rotate: Number,
}

/// Pages that share one page style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Section {
    page: Page,
    /// Repeated in the top margin of every page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    header: Option<Component>,
    /// Repeated in the bottom margin of every page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    footer: Option<Component>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    children: Vec<Component>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Page {
    size: Paper,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    margin: Option<Sides<Distance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    padding: Option<Sides<Distance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    background: Option<Paint>,
}

/// Components above or below the content of a section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Layer {
    name: String,
    /// Higher layers cover lower ones. The content of the section has order 0.
    #[serde(default = "above_content")]
    order: i32,
    children: Vec<Component>,
}

const fn above_content() -> i32 {
    1
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(number: &Number) -> bool {
    *number == Number::default()
}

impl From<Document> for model::Document {
    fn from(document: Document) -> Self {
        Self {
            metadata: model::Metadata {
                title: document.title,
                author: document.author,
                subject: document.subject,
                keywords: document.keywords,
                language: document.language,
                reading_direction: match document.reading_direction {
                    None | Some(ReadingDirection::LeftToRight) => {
                        model::ReadingDirection::LeftToRight
                    }
                    Some(ReadingDirection::RightToLeft) => model::ReadingDirection::RightToLeft,
                },
            },
            text_style: document.text_style.into(),
            watermark: document.watermark.map(|watermark| model::Watermark {
                children: to_model(watermark.children),
                degrees: watermark.rotate.0,
            }),
            sections: document.sections.into_iter().map(Into::into).collect(),
            bookmarks: if document.bookmarks {
                model::Bookmarks::FromHeadings
            } else {
                model::Bookmarks::None
            },
            ..Self::default()
        }
    }
}

impl From<Section> for model::Section {
    fn from(section: Section) -> Self {
        let edges = |sides: Option<Sides<Distance>>| {
            sides.map_or(model::Edges::ZERO, |sides| {
                sides.to_edges(|distance| distance.0)
            })
        };
        let layer = |layer: Layer| model::Layer {
            name: layer.name,
            order: layer.order,
            children: to_model(layer.children),
        };
        Self {
            page: model::PageStyle {
                size: (&section.page.size).into(),
                margin: edges(section.page.margin),
                padding: edges(section.page.padding),
                background: section.page.background.map(|color| color.0),
            },
            header: section.header.map(Into::into),
            footer: section.footer.map(Into::into),
            children: to_model(section.children),
            layers: section.layers.into_iter().map(layer).collect(),
        }
    }
}

impl TryFrom<&model::Document> for Document {
    type Error = WriteError;

    fn try_from(document: &model::Document) -> Result<Self, WriteError> {
        let metadata = &document.metadata;
        let watermark = |watermark: &model::Watermark| {
            Ok(Watermark {
                children: from_model(&watermark.children)?,
                rotate: Number(watermark.degrees),
            })
        };
        Ok(Self {
            version: VERSION,
            title: metadata.title.clone(),
            language: metadata.language.clone(),
            reading_direction: (metadata.reading_direction == model::ReadingDirection::RightToLeft)
                .then_some(ReadingDirection::RightToLeft),
            author: metadata.author.clone(),
            subject: metadata.subject.clone(),
            keywords: metadata.keywords.clone(),
            text_style: (&document.text_style).into(),
            watermark: document.watermark.as_ref().map(watermark).transpose()?,
            bookmarks: document.bookmarks == model::Bookmarks::FromHeadings,
            sections: document
                .sections
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_, WriteError>>()?,
        })
    }
}

impl TryFrom<&model::Section> for Section {
    type Error = WriteError;

    fn try_from(section: &model::Section) -> Result<Self, WriteError> {
        let page = &section.page;
        let sides = |edges: model::Edges| {
            changed(edges, model::Edges::ZERO).map(|edges| Sides::from_edges(edges, Distance))
        };
        let component =
            |component: &Option<model::Component>| component.as_ref().map(TryInto::try_into);
        let layer = |layer: &model::Layer| {
            Ok(Layer {
                name: layer.name.clone(),
                order: layer.order,
                children: from_model(&layer.children)?,
            })
        };
        Ok(Self {
            page: Page {
                size: page.size.into(),
                margin: sides(page.margin),
                padding: sides(page.padding),
                background: page.background.map(Paint),
            },
            header: component(&section.header).transpose()?,
            footer: component(&section.footer).transpose()?,
            children: from_model(&section.children)?,
            layers: section
                .layers
                .iter()
                .map(layer)
                .collect::<Result<_, WriteError>>()?,
        })
    }
}
