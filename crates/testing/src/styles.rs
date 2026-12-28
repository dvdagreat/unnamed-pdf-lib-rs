use std::ops::Range;

use document::{
    Align, Border, BoxStyle, BreakStyle, Corners, Dimension, Edges, FlexDirection, FlexItemStyle,
    FlexStyle, Justify, Length, Link, Position, TextAlign, TextStyle, percent, pt,
};
use proptest::option;
use proptest::prelude::*;
use proptest::sample::select;

use crate::color;

pub(crate) fn length() -> impl Strategy<Value = Length> {
    prop_oneof![
        3 => 0.0..40.0_f32,
        1 => Just(0.0_f32),
        1 => 0.0..2000.0_f32,
    ]
    .prop_map(pt)
}

fn size() -> impl Strategy<Value = Dimension> {
    prop_oneof![
        4 => Just(Dimension::Auto),
        1 => length().prop_map(Dimension::Length),
        1 => (0.0..200.0_f32).prop_map(percent),
    ]
}

/// Like a size, but it can be negative.
fn offset() -> impl Strategy<Value = Dimension> {
    prop_oneof![
        3 => size(),
        1 => (-60.0..0.0_f32).prop_map(|points| pt(points).into()),
    ]
}

fn edges<T, S>(side: impl Fn() -> S) -> impl Strategy<Value = Edges<T>>
where
    T: std::fmt::Debug + Copy,
    S: Strategy<Value = T>,
{
    (side(), side(), side(), side())
        .prop_map(|(top, right, bottom, left)| Edges::new(top, right, bottom, left))
}

#[derive(Clone, Copy)]
pub(crate) enum TextSizes {
    Any,
    /// Several lines fit on a page, and letters fit into their lines.
    Readable,
}

impl TextSizes {
    fn font_sizes(self) -> impl Strategy<Value = f32> {
        let (smallest, largest) = match self {
            Self::Any => (0.0_f32, 300.0_f32),
            Self::Readable => (1.0, 40.0),
        };
        prop_oneof![4 => 1.0..40.0_f32, 1 => smallest..largest]
    }

    pub(crate) fn line_heights(self) -> Range<f32> {
        match self {
            Self::Any => 0.0..3.0,
            Self::Readable => 1.0..2.0,
        }
    }
}

pub(crate) fn text_style(sizes: TextSizes) -> impl Strategy<Value = TextStyle> {
    let rarely = |chance| option::weighted(chance, any::<bool>());
    (
        option::weighted(0.2, sizes.font_sizes()),
        option::weighted(0.2, color()),
        rarely(0.2),
        rarely(0.2),
        rarely(0.2),
    )
        .prop_map(|(size, color, bold, underline, strikethrough)| TextStyle {
            size: size.map(pt),
            color,
            bold,
            underline,
            strikethrough,
            ..TextStyle::default()
        })
}

pub(crate) fn text_align() -> impl Strategy<Value = Option<TextAlign>> {
    option::weighted(
        0.3,
        select(vec![
            TextAlign::Start,
            TextAlign::End,
            TextAlign::Left,
            TextAlign::Center,
            TextAlign::Right,
            TextAlign::Justify,
        ]),
    )
}

pub(crate) fn align() -> impl Strategy<Value = Align> {
    select(vec![
        Align::Stretch,
        Align::Start,
        Align::Center,
        Align::End,
        Align::Baseline,
    ])
}

pub(crate) fn direction() -> impl Strategy<Value = Option<FlexDirection>> {
    option::of(select(vec![
        FlexDirection::Row,
        FlexDirection::Column,
        FlexDirection::RowReverse,
        FlexDirection::ColumnReverse,
    ]))
}

pub(crate) fn flex() -> impl Strategy<Value = FlexStyle> {
    let justify = select(vec![
        Justify::Start,
        Justify::Center,
        Justify::End,
        Justify::SpaceBetween,
        Justify::SpaceAround,
        Justify::SpaceEvenly,
    ]);
    (justify, align(), any::<bool>(), length(), length()).prop_map(
        |(justify, align, wraps, row_gap, column_gap)| FlexStyle {
            justify,
            align,
            wraps,
            row_gap,
            column_gap,
        },
    )
}

pub(crate) fn link() -> impl Strategy<Value = Link> {
    select(vec![
        "https://example.com/ü ?a=b",
        "mailto:someone@example.com",
        "#first",
        "#missing",
        "javascript:alert(1)",
        "",
    ])
    .prop_map(Link::from)
}

pub(crate) fn id() -> impl Strategy<Value = String> {
    select(vec!["first", "second"]).prop_map(str::to_owned)
}

/// A box that has nothing but an id and a link, and usually not even these.
pub(crate) fn named_box() -> impl Strategy<Value = BoxStyle> {
    (option::weighted(0.1, id()), option::weighted(0.05, link())).prop_map(|(id, link)| BoxStyle {
        id,
        link: link.map(Box::new),
        ..BoxStyle::default()
    })
}

/// Any style of a box. Most of it is not set, as in real designs.
pub(crate) fn any_box() -> impl Strategy<Value = BoxStyle> {
    let sizes = (size(), size(), size(), size(), size(), size());
    let look = (
        option::weighted(0.2, (length(), color())),
        prop_oneof![4 => Just(None), 1 => (length(), length()).prop_map(Some)],
        option::weighted(0.2, color()),
    );
    let position = prop_oneof![
        8 => Just(Position::Static),
        1 => Just(Position::Relative),
        1 => Just(Position::Absolute),
    ];
    let place = (position, edges(offset), edges(offset), edges(length));
    let flex = (
        0.0..3.0_f32,
        0.0..3.0_f32,
        size(),
        option::weighted(0.2, align()),
    );
    let identity = (
        prop_oneof![9 => Just(1.0), 1 => 0.0..1.0_f32],
        option::weighted(0.1, id()),
        option::weighted(0.05, link()),
    );
    (sizes, look, place, flex, breaks(), identity).prop_map(
        |(sizes, (border, radii, background), place, flex, breaks, (opacity, id, link))| {
            let (position, inset, margin, padding) = place;
            BoxStyle {
                width: sizes.0,
                height: sizes.1,
                min_width: sizes.2,
                min_height: sizes.3,
                max_width: sizes.4,
                max_height: sizes.5,
                margin,
                padding,
                border: border.map(|(width, color)| Border { width, color }),
                radius: radii.map_or(Corners::default(), |(first, second)| {
                    Corners::new(first, second, first, second)
                }),
                background,
                opacity,
                position,
                inset,
                flex: FlexItemStyle {
                    grow: flex.0,
                    shrink: flex.1,
                    basis: flex.2,
                    align_self: flex.3,
                },
                breaks,
                id,
                link: link.map(Box::new),
            }
        },
    )
}

/// A box that grows with its content and does not reach out of its place.
pub(crate) fn growing_box() -> impl Strategy<Value = BoxStyle> {
    let small = || (0.0..12.0_f32).prop_map(pt);
    (
        edges(small),
        edges(small),
        option::weighted(0.3, color()),
        breaks(),
    )
        .prop_map(|(margin, padding, background, breaks)| BoxStyle {
            margin: margin.into(),
            padding,
            background,
            breaks,
            ..BoxStyle::default()
        })
}

fn breaks() -> impl Strategy<Value = BreakStyle> {
    let rarely = || prop::bool::weighted(0.1);
    (rarely(), rarely(), rarely()).prop_map(|(before, keep_together, keep_with_next)| BreakStyle {
        before,
        keep_together,
        keep_with_next,
    })
}
