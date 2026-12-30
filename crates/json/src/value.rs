//! Lengths, colors and other single values.

use std::fmt;

use document as model;
use document::{Color, Corners, Dimension, Edges, Length, PageSize, cm, inch, mm, pt, px};
use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::choice::{LongForm, ShortOr};

/// A length in points, or text with a unit such as `20mm`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Distance(pub(crate) Length);

/// A [`Distance`], a part of the surrounding box such as `50%`, or `auto`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Extent(pub(crate) Dimension);

/// Hex notation, such as `#1d4ed8` or `#1d4ed880`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paint(pub(crate) Color);

/// A web address, or the `#id` of a component.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link(pub(crate) model::Link);

/// The `#id` of a component, written as in a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ElementId(pub(crate) String);

/// `auto`, a [`Distance`], a part of the table such as `30%`, or a share of the
/// free width such as `2fr`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColumnWidth(pub(crate) model::ColumnWidth);

const LENGTH: &str = "a number of points or text with a unit, such as `20mm`, `1cm`, `2in`, \
    `16px` or `12pt`";
const EXTENT: &str = "a length such as `20mm`, a percentage such as `50%`, or `auto`";
const COLUMN_WIDTH: &str = "a length such as `20mm`, a percentage such as `30%`, a share such as \
    `2fr`, or `auto`";

#[allow(clippy::cast_possible_truncation)]
fn finite<E: Error>(number: f64) -> Result<f32, E> {
    let number = number as f32;
    if number.is_finite() {
        Ok(number)
    } else {
        Err(E::custom("the number is too large"))
    }
}

/// Splits a number from the unit behind it.
fn split_unit(text: &str) -> Option<(f32, &str)> {
    let end = text
        .find(|character: char| character.is_ascii_alphabetic() || character == '%')
        .unwrap_or(text.len());
    let number: f32 = text[..end].trim_end().parse().ok()?;
    number.is_finite().then_some((number, &text[end..]))
}

fn parse_length(text: &str) -> Option<Length> {
    let (number, unit) = split_unit(text.trim())?;
    let length = match unit {
        "" | "pt" => pt(number),
        "mm" => mm(number),
        "cm" => cm(number),
        "in" => inch(number),
        "px" => px(number),
        _ => return None,
    };
    length.points().is_finite().then_some(length)
}

fn parse_extent(text: &str) -> Option<Dimension> {
    if text.trim() == "auto" {
        return Some(Dimension::Auto);
    }
    match split_unit(text.trim())? {
        (number, "%") => Some(Dimension::Percent(number)),
        _ => parse_length(text).map(Dimension::Length),
    }
}

fn parse_column_width(text: &str) -> Option<model::ColumnWidth> {
    if let Some((number, "fr")) = split_unit(text.trim()) {
        return Some(model::ColumnWidth::Share(number));
    }
    Some(match parse_extent(text)? {
        Dimension::Auto => model::ColumnWidth::Auto,
        Dimension::Length(length) => model::ColumnWidth::Fixed(length),
        Dimension::Percent(percent) => model::ColumnWidth::Percent(percent),
    })
}

/// Reads a number as points and text with `parse`.
struct UnitVisitor<T> {
    parse: fn(&str) -> Option<T>,
    from_points: fn(Length) -> T,
    expected: &'static str,
}

impl<T> Visitor<'_> for UnitVisitor<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.expected)
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<T, E> {
        (self.parse)(text).ok_or_else(|| E::custom(format!("`{text}` is not {}", self.expected)))
    }

    fn visit_f64<E: Error>(self, number: f64) -> Result<T, E> {
        finite(number).map(|points| (self.from_points)(pt(points)))
    }

    #[allow(clippy::cast_precision_loss)]
    fn visit_u64<E: Error>(self, number: u64) -> Result<T, E> {
        self.visit_f64(number as f64)
    }

    #[allow(clippy::cast_precision_loss)]
    fn visit_i64<E: Error>(self, number: i64) -> Result<T, E> {
        self.visit_f64(number as f64)
    }
}

/// Reads text with `parse`.
struct TextVisitor<T> {
    parse: fn(&str) -> Result<T, String>,
    expected: &'static str,
}

impl<T> Visitor<'_> for TextVisitor<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.expected)
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<T, E> {
        (self.parse)(text).map_err(E::custom)
    }
}

impl<'de> Deserialize<'de> for Distance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UnitVisitor {
            parse: |text| parse_length(text).map(Self),
            from_points: Self,
            expected: LENGTH,
        })
    }
}

impl<'de> Deserialize<'de> for Extent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UnitVisitor {
            parse: |text| parse_extent(text).map(Self),
            from_points: |length| Self(length.into()),
            expected: EXTENT,
        })
    }
}

impl<'de> Deserialize<'de> for ColumnWidth {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UnitVisitor {
            parse: |text| parse_column_width(text).map(Self),
            from_points: |length| Self(model::ColumnWidth::Fixed(length)),
            expected: COLUMN_WIDTH,
        })
    }
}

impl<'de> Deserialize<'de> for Paint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(TextVisitor {
            parse: |text| {
                text.parse()
                    .map(Self)
                    .map_err(|error: model::ParseColorError| error.to_string())
            },
            expected: "a color such as `#1d4ed8`",
        })
    }
}

impl<'de> Deserialize<'de> for Link {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(TextVisitor {
            parse: |text| Ok(Self(text.into())),
            expected: "a web address or the `#id` of a component",
        })
    }
}

impl<'de> Deserialize<'de> for ElementId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        const EXPECTED: &str = "the `#id` of a component";

        deserializer.deserialize_str(TextVisitor {
            parse: |text| {
                let id = text.strip_prefix('#');
                id.map(|id| Self(id.to_owned()))
                    .ok_or_else(|| format!("`{text}` is not {EXPECTED}"))
            },
            expected: EXPECTED,
        })
    }
}

/// Writes whole numbers without a decimal point.
#[allow(clippy::cast_possible_truncation, clippy::float_cmp)]
pub(crate) fn write_number<S: Serializer>(number: f32, serializer: S) -> Result<S::Ok, S::Error> {
    const LARGEST_EXACT: f32 = 16_777_216.0;

    if !number.is_finite() {
        return Err(serde::ser::Error::custom("the number is not finite"));
    }
    if number.fract() == 0.0 && number.abs() < LARGEST_EXACT {
        serializer.serialize_i32(number as i32)
    } else {
        serializer.serialize_f32(number)
    }
}

/// A plain number that is not a length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(transparent))]
pub(crate) struct Number(pub(crate) f32);

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        f64::deserialize(deserializer).and_then(finite).map(Self)
    }
}

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        write_number(self.0, serializer)
    }
}

impl Serialize for Distance {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        write_number(self.0.points(), serializer)
    }
}

impl Serialize for Extent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Dimension::Auto => serializer.serialize_str("auto"),
            Dimension::Length(length) => Distance(length).serialize(serializer),
            Dimension::Percent(percent) => serializer.serialize_str(&format!("{percent}%")),
        }
    }
}

impl Serialize for ColumnWidth {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            model::ColumnWidth::Auto => serializer.serialize_str("auto"),
            model::ColumnWidth::Fixed(length) => Distance(length).serialize(serializer),
            model::ColumnWidth::Percent(percent) => {
                serializer.serialize_str(&format!("{percent}%"))
            }
            model::ColumnWidth::Share(share) => serializer.serialize_str(&format!("{share}fr")),
        }
    }
}

impl Serialize for Paint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Color {
            red,
            green,
            blue,
            alpha,
        } = self.0;
        let text = if self.0.is_opaque() {
            format!("#{red:02x}{green:02x}{blue:02x}")
        } else {
            format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
        };
        serializer.serialize_str(&text)
    }
}

impl Serialize for Link {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

impl Serialize for ElementId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("#{}", self.0))
    }
}

/// One value for all sides, or an object with a value for each. Missing sides are zero.
pub(crate) type Sides<T> = ShortOr<T, EachSide<T>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(
        rename = "{T}ForEachSide",
        bound = "T: schemars::JsonSchema + Default + Serialize"
    )
)]
#[serde(
    deny_unknown_fields,
    bound(deserialize = "T: Deserialize<'de> + Default")
)]
pub(crate) struct EachSide<T> {
    #[serde(default)]
    top: T,
    #[serde(default)]
    right: T,
    #[serde(default)]
    bottom: T,
    #[serde(default)]
    left: T,
}

impl<T> LongForm for EachSide<T> {
    const EXPECTED: &'static str =
        "one value for all sides or an object with `top`, `right`, `bottom` and `left`";
}

/// A side that is not given.
impl Default for Extent {
    fn default() -> Self {
        Self(Dimension::ZERO)
    }
}

impl<T: Copy + PartialEq> Sides<T> {
    pub(crate) fn from_edges<V: Copy>(edges: Edges<V>, wrap: fn(V) -> T) -> Self {
        let [top, right, bottom, left] =
            [edges.top, edges.right, edges.bottom, edges.left].map(wrap);
        if top == right && right == bottom && bottom == left {
            Self::Short(top)
        } else {
            Self::Long(EachSide {
                top,
                right,
                bottom,
                left,
            })
        }
    }

    pub(crate) fn to_edges<V: Copy>(&self, unwrap: fn(T) -> V) -> Edges<V> {
        match self {
            Self::Short(value) => Edges::all(unwrap(*value)),
            Self::Long(each) => Edges::new(
                unwrap(each.top),
                unwrap(each.right),
                unwrap(each.bottom),
                unwrap(each.left),
            ),
        }
    }
}

/// One radius for all corners, or an object with one for each. Missing corners are square.
pub(crate) type Radius = ShortOr<Distance, EachCorner>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct EachCorner {
    top_left: Distance,
    top_right: Distance,
    bottom_right: Distance,
    bottom_left: Distance,
}

impl LongForm for EachCorner {
    const EXPECTED: &'static str = "one radius or an object with `topLeft`, `topRight`, \
        `bottomRight` and `bottomLeft`";
}

impl From<Corners> for Radius {
    fn from(corners: Corners) -> Self {
        if corners == Corners::all(corners.top_left) {
            Self::Short(Distance(corners.top_left))
        } else {
            Self::Long(EachCorner {
                top_left: Distance(corners.top_left),
                top_right: Distance(corners.top_right),
                bottom_right: Distance(corners.bottom_right),
                bottom_left: Distance(corners.bottom_left),
            })
        }
    }
}

impl From<&Radius> for Corners {
    fn from(radius: &Radius) -> Self {
        match radius {
            Radius::Short(radius) => Self::all(radius.0),
            Radius::Long(each) => Self::new(
                each.top_left.0,
                each.top_right.0,
                each.bottom_right.0,
                each.bottom_left.0,
            ),
        }
    }
}

/// One gap, or an object with one between rows and one between columns.
pub(crate) type Gap = ShortOr<Distance, EachGap>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub(crate) struct EachGap {
    pub(crate) row: Distance,
    pub(crate) column: Distance,
}

impl LongForm for EachGap {
    const EXPECTED: &'static str = "one length or an object with `row` and `column`";
}

/// A name such as `A4` or `A4 landscape`, or an object with `width` and `height`.
pub(crate) type Paper = ShortOr<PaperName, PaperSize>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PaperName(PageSize);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct PaperSize {
    width: Distance,
    height: Distance,
}

impl LongForm for PaperSize {
    const EXPECTED: &'static str =
        "a page size such as `A4` or an object with `width` and `height`";
}

const PAPERS: [(&str, PageSize); 6] = [
    ("A3", PageSize::A3),
    ("A4", PageSize::A4),
    ("A5", PageSize::A5),
    ("A6", PageSize::A6),
    ("Letter", PageSize::LETTER),
    ("Legal", PageSize::LEGAL),
];
const LANDSCAPE: &str = " landscape";

impl PaperName {
    fn parse(text: &str) -> Result<Self, String> {
        let (name, is_turned) = match text.strip_suffix(LANDSCAPE) {
            Some(name) => (name, true),
            None => (text, false),
        };
        let (_, size) = PAPERS
            .into_iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                let names = PAPERS.map(|(name, _)| name).join(", ");
                format!("`{text}` is not a page size, expected {names}, or one with `{LANDSCAPE}`")
            })?;
        Ok(Self(if is_turned { size.rotated() } else { size }))
    }

    fn text(self) -> Option<String> {
        PAPERS.into_iter().find_map(|(name, size)| {
            if size == self.0 {
                Some(name.to_owned())
            } else {
                (size.rotated() == self.0).then(|| format!("{name}{LANDSCAPE}"))
            }
        })
    }
}

impl<'de> Deserialize<'de> for PaperName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(TextVisitor {
            parse: Self::parse,
            expected: PaperSize::EXPECTED,
        })
    }
}

impl Serialize for PaperName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text().unwrap_or_default())
    }
}

impl From<PageSize> for Paper {
    fn from(size: PageSize) -> Self {
        let name = PaperName(size);
        if name.text().is_some() {
            Self::Short(name)
        } else {
            Self::Long(PaperSize {
                width: Distance(size.width),
                height: Distance(size.height),
            })
        }
    }
}

impl From<&Paper> for PageSize {
    fn from(paper: &Paper) -> Self {
        match paper {
            Paper::Short(name) => name.0,
            Paper::Long(size) => Self::new(size.width.0, size.height.0),
        }
    }
}

#[cfg(feature = "schema")]
mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    use super::{ColumnWidth, Distance, ElementId, Extent, Link, PAPERS, Paint, PaperName};

    const NUMBER: &str = r"^ *[-+]?([0-9]+\.?[0-9]*|\.[0-9]+) *";
    const UNITS: &str = "(pt|mm|cm|in|px)?";

    macro_rules! describe {
        ($type:ty, $name:literal, $schema:expr) => {
            impl JsonSchema for $type {
                fn schema_name() -> Cow<'static, str> {
                    $name.into()
                }

                fn json_schema(_: &mut SchemaGenerator) -> Schema {
                    $schema
                }
            }
        };
    }

    describe!(
        Distance,
        "Length",
        json_schema!({
            "description": "A number of points or text with a unit",
            "type": ["number", "string"],
            "pattern": format!("{NUMBER}{UNITS} *$"),
            "examples": ["20mm", "12pt", 12],
        })
    );
    describe!(
        Extent,
        "Size",
        json_schema!({
            "description": "A length, a percentage of the surrounding box, or auto",
            "type": ["number", "string"],
            "pattern": format!("{NUMBER}(%|pt|mm|cm|in|px)? *$|^ *auto *$"),
            "examples": ["50%", "20mm", "auto"],
        })
    );
    describe!(
        ColumnWidth,
        "ColumnWidth",
        json_schema!({
            "description": "A length, a percentage of the table, a share of the free width, or auto",
            "type": ["number", "string"],
            "pattern": format!("{NUMBER}(fr|%|pt|mm|cm|in|px)? *$|^ *auto *$"),
            "examples": ["2fr", "30%", "20mm", "auto"],
        })
    );
    describe!(
        Paint,
        "Color",
        json_schema!({
            "type": "string",
            "pattern": "^#([0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$",
            "examples": ["#1d4ed8"],
        })
    );
    describe!(
        Link,
        "Link",
        json_schema!({
            "description": "A web address or the #id of a component",
            "type": "string",
        })
    );
    describe!(
        ElementId,
        "ElementId",
        json_schema!({
            "description": "The #id of a component",
            "type": "string",
            "pattern": "^#",
        })
    );
    describe!(
        PaperName,
        "PageSizeName",
        json_schema!({
            "enum": PAPERS
                .iter()
                .flat_map(|(name, _)| [(*name).to_owned(), format!("{name} landscape")])
                .collect::<Vec<_>>(),
        })
    );
}

#[cfg(kani)]
mod proofs {
    use super::finite;

    #[kani::proof]
    fn a_number_is_finite_or_an_error() {
        let number: f64 = kani::any();
        if let Ok(number) = finite::<serde::de::value::Error>(number) {
            assert!(number.is_finite());
        }
    }
}
