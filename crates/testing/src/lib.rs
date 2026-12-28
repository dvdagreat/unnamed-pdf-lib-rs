//! Random documents for property tests.
//!
//! They hold everything that a design can contain, with sizes and texts that a
//! person would not choose. Numbers are valid, so every document has to render.

mod components;
mod references;
mod styles;
mod texts;

use document::{
    Bookmarks, Color, Document, Edges, Layer, Length, Metadata, PageSize, PageStyle,
    ReadingDirection, Section, Watermark, pt,
};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

pub use components::component;
pub use references::referring_document;
pub use texts::text;

/// The name of the image that pictures can show.
pub const IMAGE_NAME: &str = "image";

pub fn document() -> impl Strategy<Value = Document> {
    (
        metadata(),
        styles::text_style(styles::TextSizes::Any),
        option::weighted(0.2, watermark()),
        vec(section(), 1..3),
        any::<bool>(),
    )
        .prop_map(
            |(metadata, text_style, watermark, sections, has_bookmarks)| Document {
                metadata,
                text_style,
                watermark,
                sections,
                bookmarks: if has_bookmarks {
                    Bookmarks::FromHeadings
                } else {
                    Bookmarks::None
                },
                ..Document::default()
            },
        )
}

/// A document whose content is only in the normal flow of the page.
pub fn flowing_document() -> impl Strategy<Value = Document> {
    vec(components::flowing(), 1..8).prop_map(|children| {
        let section = Section::new(PageSize::new(pt(300.0), pt(260.0))).margin(pt(20.0));
        Document::new().section(children.into_iter().fold(section, Section::child))
    })
}

fn metadata() -> impl Strategy<Value = Metadata> {
    let language = prop::sample::select(vec!["en", "hi", "ar", "ja", "not a language"]);
    (
        option::of(text()),
        option::of(text()),
        option::of(text()),
        vec(text(), 0..3),
        option::of(language),
        any::<bool>(),
    )
        .prop_map(
            |(title, author, subject, keywords, language, is_reversed)| Metadata {
                title,
                author,
                subject,
                keywords,
                language: language.map(str::to_owned),
                reading_direction: if is_reversed {
                    ReadingDirection::RightToLeft
                } else {
                    ReadingDirection::LeftToRight
                },
            },
        )
}

fn watermark() -> impl Strategy<Value = Watermark> {
    (vec(component(), 1..3), -720.0..720.0_f32)
        .prop_map(|(children, degrees)| Watermark { children, degrees })
}

fn section() -> impl Strategy<Value = Section> {
    (
        page(),
        option::weighted(0.3, component()),
        option::weighted(0.3, component()),
        vec(component(), 0..6),
        vec(layer(), 0..2),
    )
        .prop_map(|(page, header, footer, children, layers)| Section {
            page,
            header,
            footer,
            children,
            layers,
        })
}

fn layer() -> impl Strategy<Value = Layer> {
    (text(), -2..3, vec(component(), 0..3)).prop_map(|(name, order, children)| Layer {
        name,
        order,
        children,
    })
}

/// Pages keep some space for content, because a page without any is an error.
fn page() -> impl Strategy<Value = PageStyle> {
    let size = prop_oneof![
        Just(PageSize::A4),
        Just(PageSize::A6.rotated()),
        (120.0..900.0_f32, 120.0..900.0_f32)
            .prop_map(|(width, height)| PageSize::new(pt(width), pt(height))),
    ];
    let edges = || {
        let side = || (0.0..25.0_f32).prop_map(pt);
        (side(), side(), side(), side())
            .prop_map(|(top, right, bottom, left)| Edges::<Length>::new(top, right, bottom, left))
    };
    (size, edges(), edges(), option::of(color())).prop_map(|(size, margin, padding, background)| {
        PageStyle {
            size,
            margin,
            padding,
            background,
        }
    })
}

pub(crate) fn color() -> impl Strategy<Value = Color> {
    any::<[u8; 4]>().prop_map(|[red, green, blue, alpha]| Color::rgba(red, green, blue, alpha))
}
