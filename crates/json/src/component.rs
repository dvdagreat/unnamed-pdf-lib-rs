use std::marker::PhantomData;

use document as model;
use document::{BoxStyle, ErrorCorrection, SpanContent, TextBlock};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::WriteError;
use crate::choice::{ListOr, LongForm, ShortOr};
use crate::style::{
    BlockOwner, ContainerOwner, DividerOwner, ImageOwner, StyleOf, TextAlign, TextLook, TextOwner,
    changed, mirror,
};
use crate::tagged::{Tagged, TaggedVisitor};
use crate::value::{ColumnWidth, Distance, ElementId, Link, Paint, Sides};

/// Anything that can be placed on a page. `type` says what it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum Component {
    Container(Container),
    Divider(Divider),
    Heading(Heading),
    Paragraph(Paragraph),
    Image(Image),
    QrCode(QrCode),
    List(List),
    Table(Box<Table>),
}

impl<'de> Deserialize<'de> for Component {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(TaggedVisitor(PhantomData))
    }
}

impl<'de> Tagged<'de> for Component {
    fn read<D: Deserializer<'de>>(kind: &str, fields: D) -> Result<Self, D::Error> {
        const KINDS: &[&str] = &[
            "container",
            "divider",
            "heading",
            "paragraph",
            "image",
            "qrCode",
            "list",
            "table",
        ];

        Ok(match kind {
            "container" => Self::Container(Container::deserialize(fields)?),
            "divider" => Self::Divider(Divider::deserialize(fields)?),
            "heading" => Self::Heading(Heading::deserialize(fields)?),
            "paragraph" => Self::Paragraph(Paragraph::deserialize(fields)?),
            "image" => Self::Image(Image::deserialize(fields)?),
            "qrCode" => Self::QrCode(QrCode::deserialize(fields)?),
            "list" => Self::List(List::deserialize(fields)?),
            "table" => Self::Table(Box::new(Table::deserialize(fields)?)),
            _ => return Err(D::Error::unknown_variant(kind, KINDS)),
        })
    }
}

/// A box with other components inside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Container {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<ContainerOwner>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<Component>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Heading {
    /// From 1 to 6. Screen readers use it to show the outline of the document.
    #[serde(default)]
    level: Level,
    text: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<TextOwner>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Paragraph {
    text: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<TextOwner>,
}

/// Text, or a list of pieces that can have their own style.
type Text = ShortOr<String, Vec<Span>>;

impl LongForm for Vec<Span> {
    const EXPECTED: &'static str = "text or a list of pieces of text";
    const IS_LIST: bool = true;
}

/// Text without a style of its own, or a piece of text with more detail.
type Span = ShortOr<String, SpanDetails>;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct SpanDetails {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// Shown instead of text. `pageNumber` works in headers, footers and watermarks.
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<Field>,
    /// Shows the number of the page on which this component starts instead of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    page_of: Option<ElementId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(skip_serializing_if = "TextLook::is_empty")]
    style: TextLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
enum Field {
    PageNumber,
    PageCount,
}

impl<'de> Deserialize<'de> for SpanDetails {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        struct Fields {
            text: Option<String>,
            field: Option<Field>,
            page_of: Option<ElementId>,
            link: Option<Link>,
            #[serde(default)]
            style: TextLook,
        }

        let Fields {
            text,
            field,
            page_of,
            link,
            style,
        } = Fields::deserialize(deserializer)?;
        let contents = [text.is_some(), field.is_some(), page_of.is_some()];
        if contents.into_iter().filter(|&is_set| is_set).count() != 1 {
            return Err(D::Error::custom(
                "expected exactly one of `text`, `field` and `pageOf`",
            ));
        }
        Ok(Self {
            text,
            field,
            page_of,
            link,
            style,
        })
    }
}

impl LongForm for SpanDetails {
    const EXPECTED: &'static str = "text or an object with `text`, `field` or `pageOf`";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
struct Level(#[cfg_attr(feature = "schema", schemars(range(min = 1, max = 6)))] u8);

impl Default for Level {
    fn default() -> Self {
        Self(1)
    }
}

impl<'de> Deserialize<'de> for Level {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let level = u8::deserialize(deserializer)?;
        if (1..=6).contains(&level) {
            Ok(Self(level))
        } else {
            Err(D::Error::custom(format!(
                "`{level}` is not a heading level, expected 1 to 6"
            )))
        }
    }
}

/// Shows an image that the program adds to the document under this name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Image {
    name: String,
    /// What screen readers say about the image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// The image adds nothing to the content, so screen readers skip it.
    #[serde(default, skip_serializing_if = "is_false")]
    decorative: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fit: Option<Fit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<ImageOwner>,
}

/// A line that separates content.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Divider {
    /// From top to bottom, for use in a row.
    #[serde(skip_serializing_if = "is_false")]
    vertical: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    thickness: Option<Distance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pattern: Option<LinePattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<DividerOwner>,
}

/// A code that phones can read. It needs a light background.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct QrCode {
    /// What the code contains, usually a web address.
    text: String,
    /// How much of the code can be dirty or covered. `medium` unless it is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    correction: Option<Correction>,
    /// What screen readers say. Without it, they say the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// The code adds nothing to the content, so screen readers skip it.
    #[serde(default, skip_serializing_if = "is_false")]
    decorative: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fit: Option<Fit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<ImageOwner>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
enum Correction {
    Low,
    Medium,
    Quartile,
    High,
}

mirror!(LinePattern {
    Solid,
    Dashed,
    Dotted
});
mirror!(Fit {
    Contain,
    Cover,
    Stretch
});
mirror!(VerticalAlign {
    Top,
    Middle,
    Bottom
});
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct List {
    items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    marker: Option<Marker>,
    /// The number of the first item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<u32>,
    /// The space between items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gap: Option<Distance>,
    /// The space in front of the items, which holds the markers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    indent: Option<Distance>,
    #[serde(default, skip_serializing_if = "TextLook::is_empty")]
    marker_style: TextLook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<BlockOwner>,
}

/// The name of a marker, or an object with the text to show.
type Marker = ShortOr<MarkerName, MarkerText>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub(crate) enum MarkerName {
    Bullet,
    Disc,
    Circle,
    Square,
    Number,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct MarkerText {
    text: String,
}

impl LongForm for MarkerText {
    const EXPECTED: &'static str = "a marker such as `number` or an object with `text`";
}

/// Text, or an item with other components.
type Item = ShortOr<String, ItemDetails>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ItemDetails {
    /// Shown instead of the marker of the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    marker: Option<Marker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<ContainerOwner>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<Component>,
}

impl LongForm for ItemDetails {
    const EXPECTED: &'static str = "text or an object with `children`";
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Table {
    /// Columns without an entry size themselves to their content.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    columns: Vec<Column>,
    /// Rows that name the columns. They appear again on every page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    header: Vec<Row>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rows: Vec<Row>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cell_padding: Option<Sides<Distance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vertical_align: Option<VerticalAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lines: Option<TableLines>,
    /// The background of every second row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stripes: Option<Paint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<BlockOwner>,
}

/// A width, or an object with a width and an alignment.
type Column = ShortOr<ColumnWidth, ColumnDetails>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct ColumnDetails {
    #[serde(default = "automatic")]
    width: ColumnWidth,
    /// The alignment of text that does not set its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    align: Option<TextAlign>,
}

const fn automatic() -> ColumnWidth {
    ColumnWidth(model::ColumnWidth::Auto)
}

impl LongForm for ColumnDetails {
    const EXPECTED: &'static str = "a width such as `30%` or an object with `width` and `align`";
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct TableLines {
    width: Distance,
    color: Paint,
    #[serde(default = "yes")]
    between_rows: bool,
    #[serde(default = "yes")]
    between_columns: bool,
}

const fn yes() -> bool {
    true
}

/// A list of cells, or an object with `cells` and more detail.
type Row = ListOr<Cell, RowDetails>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct RowDetails {
    cells: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    background: Option<Paint>,
    #[serde(default, skip_serializing_if = "TextLook::is_empty")]
    style: TextLook,
}

impl LongForm for RowDetails {
    const EXPECTED: &'static str = "a list of cells or an object with `cells`";
}

/// Text, or a cell with other components.
type Cell = ShortOr<String, CellDetails>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct CellDetails {
    #[serde(skip_serializing_if = "Option::is_none")]
    column_span: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    row_span: Option<u16>,
    /// Overrides the cell padding of the table.
    #[serde(skip_serializing_if = "Option::is_none")]
    cell_padding: Option<Sides<Distance>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vertical_align: Option<VerticalAlign>,
    /// The cell names its row. Screen readers read it before each value.
    #[serde(skip_serializing_if = "is_false")]
    names_row: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<Link>,
    #[serde(skip_serializing_if = "StyleOf::is_empty")]
    style: StyleOf<ContainerOwner>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<Component>,
}

impl LongForm for CellDetails {
    const EXPECTED: &'static str = "text or an object with `children`";
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(value: &bool) -> bool {
    !*value
}

pub(crate) fn to_model(components: Vec<Component>) -> Vec<model::Component> {
    components.into_iter().map(Into::into).collect()
}

pub(crate) fn from_model(components: &[model::Component]) -> Result<Vec<Component>, WriteError> {
    components.iter().map(TryInto::try_into).collect()
}

fn set_identity(style: &mut BoxStyle, id: Option<String>, link: Option<Link>) {
    style.id = id;
    style.link = link.map(|link| Box::new(link.0));
}

fn link_of(style: &BoxStyle) -> Option<Link> {
    style.link.as_deref().cloned().map(Link)
}

impl From<Component> for model::Component {
    fn from(component: Component) -> Self {
        match component {
            Component::Container(container) => {
                let Container {
                    id,
                    link,
                    style,
                    children,
                } = container;
                filled_container(id, link, &style, children).into()
            }
            Component::Divider(divider) => {
                let usual = model::Divider::default();
                let mut model = model::Divider {
                    is_vertical: divider.vertical,
                    thickness: divider.thickness.map_or(usual.thickness, |value| value.0),
                    pattern: divider.pattern.map(Into::into).unwrap_or_default(),
                    color: divider.style.color().unwrap_or(usual.color),
                    style: usual.style,
                };
                divider.style.apply_to(&mut model.style);
                set_identity(&mut model.style, divider.id, divider.link);
                model.into()
            }
            Component::Heading(heading) => {
                let mut model = model::Heading::default().level(heading.level.into());
                fill_text(&mut model.content, heading.text, &heading.style);
                set_identity(&mut model.content.box_style, heading.id, heading.link);
                model.into()
            }
            Component::Paragraph(paragraph) => {
                let mut model = model::Paragraph::default();
                fill_text(&mut model.content, paragraph.text, &paragraph.style);
                set_identity(&mut model.content.box_style, paragraph.id, paragraph.link);
                model.into()
            }
            Component::Image(image) => {
                let mut model = model::Picture::new(image.name);
                model.description = match (image.decorative, image.description) {
                    (true, _) => model::Description::Decorative,
                    (false, Some(text)) => model::Description::Text(text),
                    (false, None) => model::Description::Missing,
                };
                model.fit = image.fit.map(Into::into).unwrap_or_default();
                model.color = image.style.color();
                image.style.apply_to(&mut model.style);
                set_identity(&mut model.style, image.id, image.link);
                model.into()
            }
            Component::QrCode(code) => {
                let mut model = model::Picture::qr_code(code.text);
                if let Some(correction) = code.correction {
                    model = model.correction(correction.into());
                }
                if let Some(description) = code.description {
                    model = model.description(description);
                }
                if code.decorative {
                    model = model.decorative();
                }
                model.fit = code.fit.map(Into::into).unwrap_or_default();
                model.color = code.style.color();
                code.style.apply_to(&mut model.style);
                set_identity(&mut model.style, code.id, code.link);
                model.into()
            }
            Component::List(list) => model::List::from(list).into(),
            Component::Table(table) => model::Table::from(*table).into(),
        }
    }
}

fn filled_container(
    id: Option<String>,
    link: Option<Link>,
    style: &StyleOf<ContainerOwner>,
    children: Vec<Component>,
) -> model::Container {
    let mut container = style.to_container();
    container.children = to_model(children);
    set_identity(&mut container.style, id, link);
    container
}

fn fill_text(block: &mut TextBlock, text: Text, style: &StyleOf<TextOwner>) {
    block.spans = match text {
        ShortOr::Short(text) => vec![text.into()],
        ShortOr::Long(spans) => spans.into_iter().map(Into::into).collect(),
    };
    block.style = style.text_style();
    block.align = style.text_align();
    block.line_height = style.line_height();
    style.apply_to(&mut block.box_style);
}

impl From<Span> for model::Span {
    fn from(span: Span) -> Self {
        let details = match span {
            Span::Short(text) => return text.into(),
            Span::Long(details) => details,
        };
        Self {
            content: match (details.field, details.page_of) {
                (Some(Field::PageNumber), _) => SpanContent::PageNumber,
                (Some(Field::PageCount), _) => SpanContent::PageCount,
                (None, Some(id)) => SpanContent::PageOf(id.0),
                (None, None) => SpanContent::Text(details.text.unwrap_or_default()),
            },
            style: details.style.into(),
            link: details.link.map(|link| Box::new(link.0)),
        }
    }
}

impl From<Level> for model::HeadingLevel {
    fn from(level: Level) -> Self {
        match level.0 {
            2 => Self::Two,
            3 => Self::Three,
            4 => Self::Four,
            5 => Self::Five,
            6 => Self::Six,
            _ => Self::One,
        }
    }
}

impl From<List> for model::List {
    fn from(list: List) -> Self {
        let usual = Self::default();
        let mut model = Self {
            items: list.items.into_iter().map(Into::into).collect(),
            marker: list.marker.map(Into::into).unwrap_or_default(),
            start: list.start.unwrap_or(usual.start),
            gap: list.gap.map_or(usual.gap, |gap| gap.0),
            indent: list.indent.map(|indent| indent.0),
            text_style: list.style.text_style(),
            marker_style: list.marker_style.into(),
            style: usual.style,
        };
        list.style.apply_to(&mut model.style);
        set_identity(&mut model.style, list.id, list.link);
        model
    }
}

impl From<Item> for model::ListItem {
    fn from(item: Item) -> Self {
        match item {
            Item::Short(text) => text.into(),
            Item::Long(item) => Self {
                content: filled_container(item.id, item.link, &item.style, item.children),
                marker: item.marker.map(Into::into),
            },
        }
    }
}

impl From<Marker> for model::ListMarker {
    fn from(marker: Marker) -> Self {
        match marker {
            Marker::Long(MarkerText { text }) => Self::Text(text),
            Marker::Short(name) => match name {
                MarkerName::Bullet => Self::Bullet,
                MarkerName::Disc => Self::Disc,
                MarkerName::Circle => Self::Circle,
                MarkerName::Square => Self::Square,
                MarkerName::Number => Self::Number,
                MarkerName::LowerLetter => Self::LowerLetter,
                MarkerName::UpperLetter => Self::UpperLetter,
                MarkerName::LowerRoman => Self::LowerRoman,
                MarkerName::UpperRoman => Self::UpperRoman,
                MarkerName::None => Self::None,
            },
        }
    }
}

impl From<&model::ListMarker> for Marker {
    fn from(marker: &model::ListMarker) -> Self {
        Self::Short(match marker {
            model::ListMarker::Bullet => MarkerName::Bullet,
            model::ListMarker::Disc => MarkerName::Disc,
            model::ListMarker::Circle => MarkerName::Circle,
            model::ListMarker::Square => MarkerName::Square,
            model::ListMarker::Number => MarkerName::Number,
            model::ListMarker::LowerLetter => MarkerName::LowerLetter,
            model::ListMarker::UpperLetter => MarkerName::UpperLetter,
            model::ListMarker::LowerRoman => MarkerName::LowerRoman,
            model::ListMarker::UpperRoman => MarkerName::UpperRoman,
            model::ListMarker::None => MarkerName::None,
            model::ListMarker::Text(text) => {
                return Self::Long(MarkerText { text: text.clone() });
            }
        })
    }
}

impl From<Table> for model::Table {
    fn from(table: Table) -> Self {
        let rows = |rows: Vec<Row>| rows.into_iter().map(Into::into).collect();
        let usual = Self::default();
        let mut model = Self {
            columns: table.columns.into_iter().map(Into::into).collect(),
            header: rows(table.header),
            rows: rows(table.rows),
            cell_padding: padding_of(table.cell_padding).unwrap_or(usual.cell_padding),
            vertical_align: table.vertical_align.map(Into::into).unwrap_or_default(),
            lines: table.lines.map(|lines| model::TableLines {
                width: lines.width.0,
                color: lines.color.0,
                between_rows: lines.between_rows,
                between_columns: lines.between_columns,
            }),
            stripes: table.stripes.map(|color| color.0),
            text_style: table.style.text_style(),
            style: usual.style,
        };
        table.style.apply_to(&mut model.style);
        set_identity(&mut model.style, table.id, table.link);
        model
    }
}

fn padding_of(sides: Option<Sides<Distance>>) -> Option<model::Edges> {
    sides.map(|sides| sides.to_edges(|distance| distance.0))
}

impl From<Column> for model::Column {
    fn from(column: Column) -> Self {
        match column {
            Column::Short(width) => Self::new(width.0),
            Column::Long(details) => Self {
                width: details.width.0,
                align: details.align.map(Into::into),
            },
        }
    }
}

impl From<Row> for model::Row {
    fn from(row: Row) -> Self {
        match row {
            Row::List(cells) => Self::new(cells),
            Row::Long(row) => Self {
                background: row.background.map(|color| color.0),
                text_style: row.style.into(),
                ..Self::new(row.cells)
            },
        }
    }
}

impl From<Cell> for model::Cell {
    fn from(cell: Cell) -> Self {
        match cell {
            Cell::Short(text) => text.into(),
            Cell::Long(cell) => Self {
                content: filled_container(cell.id, cell.link, &cell.style, cell.children),
                column_span: cell.column_span.map_or(1, usize::from),
                row_span: cell.row_span.map_or(1, usize::from),
                padding: padding_of(cell.cell_padding),
                vertical_align: cell.vertical_align.map(Into::into),
                names_row: cell.names_row,
            },
        }
    }
}

impl TryFrom<&model::Component> for Component {
    type Error = WriteError;

    fn try_from(component: &model::Component) -> Result<Self, WriteError> {
        Ok(match component {
            model::Component::Container(container) => Self::Container(Container {
                id: container.style.id.clone(),
                link: link_of(&container.style),
                style: StyleOf::from_container(container),
                children: from_model(&container.children)?,
            }),
            model::Component::Divider(divider) => {
                let usual = model::Divider::default();
                Self::Divider(Divider {
                    vertical: divider.is_vertical,
                    thickness: changed(divider.thickness, usual.thickness).map(Distance),
                    pattern: changed(divider.pattern, usual.pattern).map(Into::into),
                    id: divider.style.id.clone(),
                    link: link_of(&divider.style),
                    style: StyleOf::from_divider(divider),
                })
            }
            model::Component::Heading(heading) => {
                let usual = model::Heading::default().content.box_style;
                Self::Heading(Heading {
                    level: Level(heading.level as u8),
                    text: text_of(&heading.content),
                    id: heading.content.box_style.id.clone(),
                    link: link_of(&heading.content.box_style),
                    style: StyleOf::from_text(&heading.content, &usual),
                })
            }
            model::Component::Paragraph(paragraph) => Self::Paragraph(Paragraph {
                text: text_of(&paragraph.content),
                id: paragraph.content.box_style.id.clone(),
                link: link_of(&paragraph.content.box_style),
                style: StyleOf::from_text(&paragraph.content, &BoxStyle::default()),
            }),
            model::Component::Picture(picture) => match &picture.image {
                model::ImageSource::QrCode { text, correction } => {
                    Self::QrCode(QrCode::new(picture, text, *correction))
                }
                _ => Self::Image(Image::try_from(picture)?),
            },
            model::Component::List(list) => Self::List(List::try_from(&**list)?),
            model::Component::Table(table) => Self::Table(Box::new(Table::try_from(&**table)?)),
        })
    }
}

fn text_of(block: &TextBlock) -> Text {
    if let [span] = block.spans.as_slice()
        && let ShortOr::Short(text) = Span::from(span)
    {
        return ShortOr::Short(text);
    }
    ShortOr::Long(block.spans.iter().map(Into::into).collect())
}

impl From<&model::Span> for Span {
    fn from(span: &model::Span) -> Self {
        let mut details = SpanDetails {
            link: span.link.as_deref().cloned().map(Link),
            style: (&span.style).into(),
            ..SpanDetails::default()
        };
        match &span.content {
            SpanContent::Text(text) => details.text = Some(text.clone()),
            SpanContent::PageNumber => details.field = Some(Field::PageNumber),
            SpanContent::PageCount => details.field = Some(Field::PageCount),
            SpanContent::PageOf(id) => details.page_of = Some(ElementId(id.clone())),
        }
        match details {
            SpanDetails {
                text: Some(text),
                link: None,
                style,
                ..
            } if style.is_empty() => Self::Short(text),
            details => Self::Long(details),
        }
    }
}

impl QrCode {
    fn new(picture: &model::Picture, text: &str, correction: ErrorCorrection) -> Self {
        let usual = model::Picture::qr_code(text);
        Self {
            text: text.to_owned(),
            correction: changed(correction, ErrorCorrection::default()).map(Into::into),
            description: match &picture.description {
                model::Description::Text(text) if picture.description != usual.description => {
                    Some(text.clone())
                }
                _ => None,
            },
            decorative: picture.description == model::Description::Decorative,
            fit: changed(picture.fit, model::Fit::default()).map(Into::into),
            id: picture.style.id.clone(),
            link: link_of(&picture.style),
            style: StyleOf::from_image(&picture.style, &usual.style, picture.color),
        }
    }
}

impl From<ErrorCorrection> for Correction {
    fn from(correction: ErrorCorrection) -> Self {
        match correction {
            ErrorCorrection::Low => Self::Low,
            ErrorCorrection::Medium => Self::Medium,
            ErrorCorrection::Quartile => Self::Quartile,
            ErrorCorrection::High => Self::High,
        }
    }
}

impl From<Correction> for ErrorCorrection {
    fn from(correction: Correction) -> Self {
        match correction {
            Correction::Low => Self::Low,
            Correction::Medium => Self::Medium,
            Correction::Quartile => Self::Quartile,
            Correction::High => Self::High,
        }
    }
}

impl TryFrom<&model::Picture> for Image {
    type Error = WriteError;

    fn try_from(picture: &model::Picture) -> Result<Self, WriteError> {
        let model::ImageSource::Named(name) = &picture.image else {
            return Err(WriteError::UnnamedImage);
        };
        let usual = model::Picture::new("").style;
        Ok(Self {
            name: name.clone(),
            description: match &picture.description {
                model::Description::Text(text) => Some(text.clone()),
                _ => None,
            },
            decorative: picture.description == model::Description::Decorative,
            fit: changed(picture.fit, model::Fit::default()).map(Into::into),
            id: picture.style.id.clone(),
            link: link_of(&picture.style),
            style: StyleOf::from_image(&picture.style, &usual, picture.color),
        })
    }
}

impl TryFrom<&model::List> for List {
    type Error = WriteError;

    fn try_from(list: &model::List) -> Result<Self, WriteError> {
        let usual = model::List::default();
        Ok(Self {
            items: list
                .items
                .iter()
                .map(Item::try_from)
                .collect::<Result<_, _>>()?,
            marker: (list.marker != usual.marker).then(|| (&list.marker).into()),
            start: changed(list.start, usual.start),
            gap: changed(list.gap, usual.gap).map(Distance),
            indent: list.indent.map(Distance),
            marker_style: (&list.marker_style).into(),
            id: list.style.id.clone(),
            link: link_of(&list.style),
            style: StyleOf::from_block(&list.style, &list.text_style),
        })
    }
}

/// The text of a container that holds nothing but one plain paragraph.
fn plain_text(container: &model::Container) -> Option<String> {
    let [model::Component::Paragraph(paragraph)] = container.children.as_slice() else {
        return None;
    };
    let [span] = paragraph.content.spans.as_slice() else {
        return None;
    };
    let SpanContent::Text(text) = &span.content else {
        return None;
    };
    let plain = model::Container::new().child(model::Paragraph::new(text.as_str()));
    (*container == plain).then(|| text.clone())
}

impl TryFrom<&model::ListItem> for Item {
    type Error = WriteError;

    fn try_from(item: &model::ListItem) -> Result<Self, WriteError> {
        if let (None, Some(text)) = (&item.marker, plain_text(&item.content)) {
            return Ok(Self::Short(text));
        }
        Ok(Self::Long(ItemDetails {
            marker: item.marker.as_ref().map(Into::into),
            id: item.content.style.id.clone(),
            link: link_of(&item.content.style),
            style: StyleOf::from_container(&item.content),
            children: from_model(&item.content.children)?,
        }))
    }
}

impl TryFrom<&model::Table> for Table {
    type Error = WriteError;

    fn try_from(table: &model::Table) -> Result<Self, WriteError> {
        let rows = |rows: &[model::Row]| rows.iter().map(Row::try_from).collect::<Result<_, _>>();
        let usual = model::Table::default();
        Ok(Self {
            columns: table.columns.iter().map(Into::into).collect(),
            header: rows(&table.header)?,
            rows: rows(&table.rows)?,
            cell_padding: changed(table.cell_padding, usual.cell_padding)
                .map(|padding| Sides::from_edges(padding, Distance)),
            vertical_align: changed(table.vertical_align, usual.vertical_align).map(Into::into),
            lines: table.lines.map(|lines| TableLines {
                width: Distance(lines.width),
                color: Paint(lines.color),
                between_rows: lines.between_rows,
                between_columns: lines.between_columns,
            }),
            stripes: table.stripes.map(Paint),
            id: table.style.id.clone(),
            link: link_of(&table.style),
            style: StyleOf::from_block(&table.style, &table.text_style),
        })
    }
}

impl From<&model::Column> for Column {
    fn from(column: &model::Column) -> Self {
        let width = ColumnWidth(column.width);
        match column.align {
            None => Self::Short(width),
            Some(align) => Self::Long(ColumnDetails {
                width,
                align: Some(align.into()),
            }),
        }
    }
}

impl TryFrom<&model::Row> for Row {
    type Error = WriteError;

    fn try_from(row: &model::Row) -> Result<Self, WriteError> {
        let cells = row
            .cells
            .iter()
            .map(Cell::try_from)
            .collect::<Result<_, _>>()?;
        let style = TextLook::from(&row.text_style);
        if row.background.is_none() && style.is_empty() {
            return Ok(Self::List(cells));
        }
        Ok(Self::Long(RowDetails {
            cells,
            background: row.background.map(Paint),
            style,
        }))
    }
}

impl TryFrom<&model::Cell> for Cell {
    type Error = WriteError;

    fn try_from(cell: &model::Cell) -> Result<Self, WriteError> {
        let usual = model::Cell::default();
        let details = CellDetails {
            column_span: changed(cell.column_span, usual.column_span).map(to_span),
            row_span: changed(cell.row_span, usual.row_span).map(to_span),
            cell_padding: cell
                .padding
                .map(|padding| Sides::from_edges(padding, Distance)),
            vertical_align: cell.vertical_align.map(Into::into),
            names_row: cell.names_row,
            ..CellDetails::default()
        };
        if details == CellDetails::default()
            && let Some(text) = plain_text(&cell.content)
        {
            return Ok(Self::Short(text));
        }
        Ok(Self::Long(CellDetails {
            id: cell.content.style.id.clone(),
            link: link_of(&cell.content.style),
            style: StyleOf::from_container(&cell.content),
            children: from_model(&cell.content.children)?,
            ..details
        }))
    }
}

fn to_span(count: usize) -> u16 {
    u16::try_from(count).unwrap_or(u16::MAX)
}
