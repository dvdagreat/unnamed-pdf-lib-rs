use document::{
    BoxStyle, Cell, Color, Column, ColumnWidth, Component, Container, Divider, ErrorCorrection,
    Fit, Heading, HeadingLevel, Length, LinePattern, List, ListItem, ListMarker, Paragraph,
    Picture, Row, Table, TableLines, TextBlock, VerticalAlign, pt,
};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;
use proptest::sample::select;

use crate::styles::{
    TextSizes, any_box, direction, flex, growing_box, length, named_box, text_align, text_style,
};
use crate::texts::spans;
use crate::{IMAGE_NAME, color, text};

/// Any component with any style, up to a few levels deep.
pub fn component() -> impl Strategy<Value = Component> {
    let leaf = prop_oneof![
        6 => paragraph(any_box().boxed(), TextSizes::Any),
        2 => heading(any_box().boxed(), TextSizes::Any),
        1 => picture(),
        1 => divider(any_box().boxed()),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            4 => container(inner.clone(), any_box().boxed()),
            1 => list(inner.clone(), any_box().boxed(), TextSizes::Any),
            1 => table(inner, any_box().boxed()),
        ]
    })
}

/// Components in the normal flow, without fixed sizes or positions.
pub(crate) fn flowing() -> impl Strategy<Value = Component> {
    let leaf = prop_oneof![
        6 => paragraph(growing_box().boxed(), TextSizes::Readable),
        2 => heading(growing_box().boxed(), TextSizes::Readable),
        1 => divider(growing_box().boxed()),
    ];
    leaf.prop_recursive(2, 16, 4, |inner| {
        let plain = (vec(inner.clone(), 0..4), growing_box()).prop_map(|(children, style)| {
            Container {
                style,
                children,
                ..Container::default()
            }
            .into()
        });
        prop_oneof![
            3 => plain,
            1 => list(inner.clone(), growing_box().boxed(), TextSizes::Readable),
            1 => table(inner, growing_box().boxed()),
        ]
    })
}

fn text_block(
    style: BoxedStrategy<BoxStyle>,
    sizes: TextSizes,
) -> impl Strategy<Value = TextBlock> {
    (
        spans(sizes),
        text_style(sizes),
        text_align(),
        option::weighted(0.2, sizes.line_heights()),
        style,
    )
        .prop_map(|(spans, style, align, line_height, box_style)| TextBlock {
            spans,
            style,
            align,
            line_height,
            box_style,
        })
}

fn paragraph(style: BoxedStrategy<BoxStyle>, sizes: TextSizes) -> impl Strategy<Value = Component> {
    text_block(style, sizes).prop_map(|content| Paragraph { content }.into())
}

fn heading(style: BoxedStrategy<BoxStyle>, sizes: TextSizes) -> impl Strategy<Value = Component> {
    let level = select(vec![
        HeadingLevel::One,
        HeadingLevel::Two,
        HeadingLevel::Three,
        HeadingLevel::Six,
    ]);
    (text_block(style, sizes), level).prop_map(|(content, level)| Heading { level, content }.into())
}

fn picture() -> impl Strategy<Value = Component> {
    let source = prop_oneof![
        3 => Just(Picture::new(IMAGE_NAME)),
        1 => Just(Picture::new("missing")),
        1 => text().prop_map(Picture::qr_code),
        1 => Just(Picture::qr_code("too long ".repeat(400))),
    ];
    let correction = select(vec![ErrorCorrection::Low, ErrorCorrection::High]);
    let fit = select(vec![Fit::Contain, Fit::Cover, Fit::Stretch]);
    (source, correction, fit, any_box(), option::of(color())).prop_map(
        |(picture, correction, fit, style, color)| {
            let mut picture = picture.correction(correction).fit(fit);
            picture.style = style;
            picture.color = color;
            picture.into()
        },
    )
}

fn divider(style: BoxedStrategy<BoxStyle>) -> impl Strategy<Value = Component> {
    let pattern = select(vec![
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
    ]);
    // Very thin lines have very many dashes, but only as one instruction.
    let thickness = prop_oneof![0.0..8.0_f32, Just(0.001)].prop_map(pt);
    (style, any::<bool>(), thickness, color(), pattern).prop_map(
        |(style, is_vertical, thickness, color, pattern)| {
            Divider {
                style,
                is_vertical,
                thickness,
                color,
                pattern,
            }
            .into()
        },
    )
}

fn container(
    inner: impl Strategy<Value = Component>,
    style: BoxedStrategy<BoxStyle>,
) -> impl Strategy<Value = Component> {
    (
        vec(inner, 0..4),
        style,
        direction(),
        flex(),
        text_style(TextSizes::Any),
        text_align(),
    )
        .prop_map(
            |(children, style, direction, flex, text_style, text_align)| {
                Container {
                    style,
                    direction,
                    flex,
                    text_style,
                    text_align,
                    children,
                }
                .into()
            },
        )
}

fn marker() -> impl Strategy<Value = ListMarker> {
    prop_oneof![
        select(vec![
            ListMarker::Bullet,
            ListMarker::Circle,
            ListMarker::Square,
            ListMarker::Number,
            ListMarker::LowerLetter,
            ListMarker::UpperRoman,
            ListMarker::None,
        ]),
        text().prop_map(ListMarker::Text),
    ]
}

fn list(
    inner: impl Strategy<Value = Component>,
    style: BoxedStrategy<BoxStyle>,
    sizes: TextSizes,
) -> impl Strategy<Value = Component> {
    let item = (
        vec(inner, 0..3),
        named_box(),
        option::weighted(0.1, marker()),
    )
        .prop_map(|(children, style, marker)| ListItem {
            content: Container {
                style,
                children,
                ..Container::default()
            },
            marker,
        });
    let start = prop_oneof![Just(0), Just(1), Just(u32::MAX), any::<u32>()];
    let indent = option::weighted(0.2, (0.0..30.0_f32).prop_map(pt));
    (
        style,
        vec(item, 0..5),
        marker(),
        start,
        indent,
        text_style(sizes),
    )
        .prop_map(|(style, items, marker, start, indent, marker_style)| {
            List {
                style,
                items,
                marker,
                start,
                indent,
                marker_style,
                ..List::default()
            }
            .into()
        })
}

fn table(
    inner: impl Strategy<Value = Component> + Clone + 'static,
    style: BoxedStrategy<BoxStyle>,
) -> impl Strategy<Value = Component> {
    let width = prop_oneof![
        Just(ColumnWidth::Auto),
        length().prop_map(ColumnWidth::Fixed),
        (0.0..150.0_f32).prop_map(ColumnWidth::Percent),
        (0.0..5.0_f32).prop_map(ColumnWidth::Share),
    ];
    let column = (width, text_align()).prop_map(|(width, align)| Column { width, align });
    let row = || {
        (
            vec(cell(inner.clone()), 0..4),
            option::weighted(0.2, color()),
        )
            .prop_map(|(cells, background)| Row {
                background,
                ..Row::new(cells)
            })
    };
    let lines = (length(), color(), any::<bool>(), any::<bool>()).prop_map(
        |(width, color, between_rows, between_columns): (Length, Color, bool, bool)| TableLines {
            width,
            color,
            between_rows,
            between_columns,
        },
    );
    (
        style,
        vec(column, 0..4),
        vec(row(), 0..2),
        vec(row(), 0..5),
        option::weighted(0.3, lines),
    )
        .prop_map(|(style, columns, header, rows, lines)| {
            Table {
                style,
                columns,
                header,
                rows,
                lines,
                ..Table::default()
            }
            .into()
        })
}

fn cell(inner: impl Strategy<Value = Component>) -> impl Strategy<Value = Cell> {
    // Zero is not a valid number of columns or rows. It counts as one.
    let span = || prop_oneof![6 => Just(1_usize), 1 => 0..5_usize, 1 => Just(60_000)];
    let align = option::weighted(
        0.2,
        select(vec![
            VerticalAlign::Top,
            VerticalAlign::Middle,
            VerticalAlign::Bottom,
        ]),
    );
    (
        vec(inner, 0..3),
        named_box(),
        span(),
        span(),
        align,
        any::<bool>(),
    )
        .prop_map(
            |(children, style, column_span, row_span, vertical_align, names_row)| Cell {
                content: Container {
                    style,
                    children,
                    ..Container::default()
                },
                column_span,
                row_span,
                vertical_align,
                names_row,
                ..Cell::default()
            },
        )
}
