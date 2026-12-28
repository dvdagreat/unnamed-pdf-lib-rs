//! How components look. One `style` object holds what CSS would.

use std::marker::PhantomData;

use document as model;
use document::{BoxStyle, BreakStyle, Container, Dimension, FlexItemStyle, FlexStyle, TextStyle};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::choice::ShortOr;
use crate::value::{Distance, EachGap, Extent, Gap, Number, Paint, Radius, Sides};

/// Everything that is not set has its default or comes from the component around it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_width: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_height: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_width: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_height: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    margin: Option<Sides<Extent>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    padding: Option<Sides<Distance>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    border: Option<Border>,
    #[serde(skip_serializing_if = "Option::is_none")]
    radius: Option<Radius>,
    #[serde(skip_serializing_if = "Option::is_none")]
    background: Option<Paint>,
    /// From 0, which is invisible, to 1. The component fades as a whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    opacity: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<Position>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    right: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bottom: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    left: Option<Extent>,

    /// The share of free space that the component takes in a row or column.
    #[serde(skip_serializing_if = "Option::is_none")]
    grow: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shrink: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    basis: Option<Extent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    align_self: Option<Align>,

    /// Starts the component on a new page.
    #[serde(skip_serializing_if = "Option::is_none")]
    break_before: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_together: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_with_next: Option<bool>,

    /// Places children in a row or column. Without it, they are below each other.
    #[serde(skip_serializing_if = "Option::is_none")]
    direction: Option<Direction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    justify: Option<Justify>,
    #[serde(skip_serializing_if = "Option::is_none")]
    align: Option<Align>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wrap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gap: Option<Gap>,

    #[serde(skip_serializing_if = "Option::is_none")]
    font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    font_size: Option<Distance>,
    /// The color of text, or of the parts of an SVG image that use `currentColor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<Paint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strikethrough: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_align: Option<TextAlign>,
    /// A multiple of the font size.
    #[serde(skip_serializing_if = "Option::is_none")]
    line_height: Option<Number>,
}

/// The part of a style that belongs to text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct TextLook {
    #[serde(skip_serializing_if = "Option::is_none")]
    font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    font_size: Option<Distance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<Paint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strikethrough: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Border {
    width: Distance,
    color: Paint,
}

/// Defines an enum with the same values as one of the document model.
macro_rules! mirror {
    ($name:ident { $($value:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        #[serde(rename_all = "camelCase")]
        pub(crate) enum $name {
            $($value),+
        }

        impl From<::document::$name> for $name {
            fn from(value: ::document::$name) -> Self {
                match value {
                    $(::document::$name::$value => Self::$value),+
                }
            }
        }

        impl From<$name> for ::document::$name {
            fn from(value: $name) -> Self {
                match value {
                    $($name::$value => Self::$value),+
                }
            }
        }
    };
}
pub(crate) use mirror;

mirror!(Position {
    Static,
    Relative,
    Absolute
});
mirror!(Align {
    Stretch,
    Start,
    Center,
    End,
    Baseline
});
mirror!(Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly
});
mirror!(TextAlign {
    Start,
    End,
    Left,
    Center,
    Right,
    Justify
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub(crate) enum Direction {
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

impl From<model::FlexDirection> for Direction {
    fn from(direction: model::FlexDirection) -> Self {
        match direction {
            model::FlexDirection::Row => Self::Row,
            model::FlexDirection::Column => Self::Column,
            model::FlexDirection::RowReverse => Self::RowReverse,
            model::FlexDirection::ColumnReverse => Self::ColumnReverse,
        }
    }
}

impl From<Direction> for model::FlexDirection {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Row => Self::Row,
            Direction::Column => Self::Column,
            Direction::RowReverse => Self::RowReverse,
            Direction::ColumnReverse => Self::ColumnReverse,
        }
    }
}

/// Whose style it is, which decides what it can hold.
pub(crate) trait Owner {
    const NAME: &'static str;
    #[cfg(feature = "schema")]
    const SCHEMA_NAME: &'static str;
    const HAS_CHILDREN: bool = false;
    const HAS_TEXT: bool = true;
    const HAS_TEXT_ALIGN: bool = false;
    const HAS_LINES: bool = false;
}

macro_rules! owners {
    ($($owner:ident is $name:literal, $schema:literal { $($property:ident = $value:literal),* })+) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq)]
            pub(crate) enum $owner {}

            impl Owner for $owner {
                const NAME: &'static str = $name;
                #[cfg(feature = "schema")]
                const SCHEMA_NAME: &'static str = $schema;
                $(const $property: bool = $value;)*
            }
        )+
    };
}

owners! {
    TextOwner is "text", "TextStyle" { HAS_TEXT_ALIGN = true, HAS_LINES = true }
    ContainerOwner is "a container", "ContainerStyle" { HAS_CHILDREN = true, HAS_TEXT_ALIGN = true }
    BlockOwner is "a list or table", "BlockStyle" {}
    ImageOwner is "an image", "ImageStyle" { HAS_TEXT = false }
    DividerOwner is "a divider", "DividerStyle" { HAS_TEXT = false }
}

fn has_effect<O: Owner>(property: &str) -> bool {
    match property {
        "direction" | "justify" | "align" | "wrap" | "gap" => O::HAS_CHILDREN,
        "fontFamily" | "fontSize" | "bold" | "italic" | "underline" | "strikethrough" => {
            O::HAS_TEXT
        }
        "textAlign" => O::HAS_TEXT_ALIGN,
        "lineHeight" => O::HAS_LINES,
        _ => true,
    }
}

/// A [`Style`] without anything that has no effect on its owner.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub(crate) struct StyleOf<O> {
    style: Style,
    #[serde(skip)]
    owner: PhantomData<O>,
}

#[cfg(feature = "schema")]
impl<O: Owner> schemars::JsonSchema for StyleOf<O> {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        O::SCHEMA_NAME.into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut schema = Style::json_schema(generator);
        let properties = schema
            .get_mut("properties")
            .and_then(serde_json::Value::as_object_mut);
        if let Some(properties) = properties {
            properties.retain(|name, _| has_effect::<O>(name));
        }
        schema
    }
}

impl<O> Default for StyleOf<O> {
    fn default() -> Self {
        Self::new(Style::default())
    }
}

impl<'de, O: Owner> Deserialize<'de> for StyleOf<O> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let style = Style::deserialize(deserializer)?;
        match style.first_without_effect::<O>() {
            None => Ok(Self::new(style)),
            Some(name) => Err(D::Error::custom(format!(
                "`{name}` has no effect on {}",
                O::NAME
            ))),
        }
    }
}

impl<O> StyleOf<O> {
    const fn new(style: Style) -> Self {
        Self {
            style,
            owner: PhantomData,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.style == Style::default()
    }

    /// Changes only what the style sets.
    pub(crate) fn apply_to(&self, target: &mut BoxStyle) {
        self.style.apply_to_box(target);
    }

    pub(crate) fn text_style(&self) -> TextStyle {
        self.style.text_look().into()
    }

    pub(crate) fn text_align(&self) -> Option<model::TextAlign> {
        self.style.text_align.map(Into::into)
    }
}

impl StyleOf<TextOwner> {
    pub(crate) fn from_text(text: &model::TextBlock, usual: &BoxStyle) -> Self {
        let mut style = Style::from_box(&text.box_style, usual);
        style.set_text(&text.style);
        style.text_align = text.align.map(Into::into);
        style.line_height = text.line_height.map(Number);
        Self::new(style)
    }

    pub(crate) fn line_height(&self) -> Option<f32> {
        self.style.line_height.map(|factor| factor.0)
    }
}

impl StyleOf<ContainerOwner> {
    pub(crate) fn from_container(container: &Container) -> Self {
        let mut style = Style::from_box(&container.style, &BoxStyle::default());
        style.set_text(&container.text_style);
        style.text_align = container.text_align.map(Into::into);
        let flex = &container.flex;
        let usual = FlexStyle::default();
        style.direction = container.direction.map(Into::into);
        style.justify = changed(flex.justify, usual.justify).map(Into::into);
        style.align = changed(flex.align, usual.align).map(Into::into);
        style.wrap = changed(flex.wraps, usual.wraps);
        style.gap = if flex.row_gap == flex.column_gap {
            changed(flex.row_gap, usual.row_gap).map(|gap| ShortOr::Short(Distance(gap)))
        } else {
            Some(ShortOr::Long(EachGap {
                row: Distance(flex.row_gap),
                column: Distance(flex.column_gap),
            }))
        };
        Self::new(style)
    }

    /// A container with this style and no children.
    pub(crate) fn to_container(&self) -> Container {
        let style = &self.style;
        let mut container = Container {
            direction: style.direction.map(Into::into),
            text_style: self.text_style(),
            text_align: self.text_align(),
            ..Container::default()
        };
        self.apply_to(&mut container.style);
        let flex = &mut container.flex;
        set(&mut flex.justify, style.justify.map(Into::into));
        set(&mut flex.align, style.align.map(Into::into));
        set(&mut flex.wraps, style.wrap);
        if let Some(gap) = &style.gap {
            (flex.row_gap, flex.column_gap) = match gap {
                ShortOr::Short(gap) => (gap.0, gap.0),
                ShortOr::Long(each) => (each.row.0, each.column.0),
            };
        }
        container
    }
}

impl StyleOf<BlockOwner> {
    pub(crate) fn from_block(style: &BoxStyle, text: &TextStyle) -> Self {
        let mut block = Style::from_box(style, &BoxStyle::default());
        block.set_text(text);
        Self::new(block)
    }
}

impl StyleOf<ImageOwner> {
    pub(crate) fn from_image(
        style: &BoxStyle,
        usual: &BoxStyle,
        color: Option<model::Color>,
    ) -> Self {
        let mut image = Style::from_box(style, usual);
        image.color = color.map(Paint);
        Self::new(image)
    }

    pub(crate) fn color(&self) -> Option<model::Color> {
        self.style.color.map(|color| color.0)
    }
}

impl StyleOf<DividerOwner> {
    pub(crate) fn from_divider(divider: &model::Divider) -> Self {
        let usual = model::Divider::default();
        let mut style = Style::from_box(&divider.style, &usual.style);
        style.color = changed(divider.color, usual.color).map(Paint);
        Self::new(style)
    }

    pub(crate) fn color(&self) -> Option<model::Color> {
        self.style.color.map(|color| color.0)
    }
}

impl Style {
    fn first_without_effect<O: Owner>(&self) -> Option<&'static str> {
        [
            ("direction", self.direction.is_some()),
            ("justify", self.justify.is_some()),
            ("align", self.align.is_some()),
            ("wrap", self.wrap.is_some()),
            ("gap", self.gap.is_some()),
            ("fontFamily", self.font_family.is_some()),
            ("fontSize", self.font_size.is_some()),
            ("bold", self.bold.is_some()),
            ("italic", self.italic.is_some()),
            ("underline", self.underline.is_some()),
            ("strikethrough", self.strikethrough.is_some()),
            ("textAlign", self.text_align.is_some()),
            ("lineHeight", self.line_height.is_some()),
        ]
        .into_iter()
        .find(|&(name, is_set)| is_set && !has_effect::<O>(name))
        .map(|(name, _)| name)
    }

    /// Keeps what is different from the usual style of a component.
    fn from_box(style: &BoxStyle, usual: &BoxStyle) -> Self {
        let extent = |value: Dimension, usual: Dimension| changed(value, usual).map(Extent);
        Self {
            width: extent(style.width, usual.width),
            height: extent(style.height, usual.height),
            min_width: extent(style.min_width, usual.min_width),
            min_height: extent(style.min_height, usual.min_height),
            max_width: extent(style.max_width, usual.max_width),
            max_height: extent(style.max_height, usual.max_height),
            margin: changed(style.margin, usual.margin)
                .map(|margin| Sides::from_edges(margin, Extent)),
            padding: changed(style.padding, usual.padding)
                .map(|padding| Sides::from_edges(padding, Distance)),
            border: style.border.map(|border| Border {
                width: Distance(border.width),
                color: Paint(border.color),
            }),
            radius: changed(style.radius, usual.radius).map(Into::into),
            background: style.background.map(Paint),
            opacity: changed(style.opacity, usual.opacity).map(Number),
            position: changed(style.position, usual.position).map(Into::into),
            top: extent(style.inset.top, usual.inset.top),
            right: extent(style.inset.right, usual.inset.right),
            bottom: extent(style.inset.bottom, usual.inset.bottom),
            left: extent(style.inset.left, usual.inset.left),
            grow: changed(style.flex.grow, usual.flex.grow).map(Number),
            shrink: changed(style.flex.shrink, usual.flex.shrink).map(Number),
            basis: extent(style.flex.basis, usual.flex.basis),
            align_self: style.flex.align_self.map(Into::into),
            break_before: changed(style.breaks.before, usual.breaks.before),
            keep_together: changed(style.breaks.keep_together, usual.breaks.keep_together),
            keep_with_next: changed(style.breaks.keep_with_next, usual.breaks.keep_with_next),
            ..Self::default()
        }
    }

    fn apply_to_box(&self, target: &mut BoxStyle) {
        let set_extent = |target: &mut Dimension, value: Option<Extent>| {
            set(target, value.map(|extent| extent.0));
        };
        set_extent(&mut target.width, self.width);
        set_extent(&mut target.height, self.height);
        set_extent(&mut target.min_width, self.min_width);
        set_extent(&mut target.min_height, self.min_height);
        set_extent(&mut target.max_width, self.max_width);
        set_extent(&mut target.max_height, self.max_height);
        let margin = self.margin.as_ref();
        set(
            &mut target.margin,
            margin.map(|margin| margin.to_edges(|extent| extent.0)),
        );
        let padding = self.padding.as_ref();
        set(
            &mut target.padding,
            padding.map(|padding| padding.to_edges(|distance| distance.0)),
        );
        if let Some(border) = self.border {
            target.border = Some(model::Border {
                width: border.width.0,
                color: border.color.0,
            });
        }
        set(&mut target.radius, self.radius.as_ref().map(Into::into));
        if let Some(background) = self.background {
            target.background = Some(background.0);
        }
        set(&mut target.opacity, self.opacity.map(|number| number.0));
        set(&mut target.position, self.position.map(Into::into));
        set_extent(&mut target.inset.top, self.top);
        set_extent(&mut target.inset.right, self.right);
        set_extent(&mut target.inset.bottom, self.bottom);
        set_extent(&mut target.inset.left, self.left);

        let FlexItemStyle {
            grow,
            shrink,
            basis,
            align_self,
        } = &mut target.flex;
        set(grow, self.grow.map(|number| number.0));
        set(shrink, self.shrink.map(|number| number.0));
        set_extent(basis, self.basis);
        if let Some(align) = self.align_self {
            *align_self = Some(align.into());
        }

        let BreakStyle {
            before,
            keep_together,
            keep_with_next,
        } = &mut target.breaks;
        set(before, self.break_before);
        set(keep_together, self.keep_together);
        set(keep_with_next, self.keep_with_next);
    }

    fn set_text(&mut self, text: &TextStyle) {
        let look = TextLook::from(text);
        self.font_family = look.font_family;
        self.font_size = look.font_size;
        self.color = look.color;
        self.bold = look.bold;
        self.italic = look.italic;
        self.underline = look.underline;
        self.strikethrough = look.strikethrough;
    }

    fn text_look(&self) -> TextLook {
        TextLook {
            font_family: self.font_family.clone(),
            font_size: self.font_size,
            color: self.color,
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strikethrough: self.strikethrough,
        }
    }
}

impl TextLook {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl From<&TextStyle> for TextLook {
    fn from(style: &TextStyle) -> Self {
        Self {
            font_family: style.family.clone(),
            font_size: style.size.map(Distance),
            color: style.color.map(Paint),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
        }
    }
}

impl From<TextLook> for TextStyle {
    fn from(look: TextLook) -> Self {
        Self {
            family: look.font_family,
            size: look.font_size.map(|size| size.0),
            color: look.color.map(|color| color.0),
            bold: look.bold,
            italic: look.italic,
            underline: look.underline,
            strikethrough: look.strikethrough,
        }
    }
}

pub(crate) fn changed<T: Copy + PartialEq>(value: T, usual: T) -> Option<T> {
    (value != usual).then_some(value)
}

pub(crate) fn set<T>(target: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *target = value;
    }
}
