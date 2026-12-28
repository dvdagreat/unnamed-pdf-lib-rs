use document::{
    BoxStyle, Component, Container, Divider, Document, Heading, List, ListItem, PageSize,
    Paragraph, Position, Row, Section, Span, Table, pt,
};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;

use crate::components::flowing;

/// One of the things that a document with references is made of.
#[derive(Clone, Debug)]
enum Piece {
    Filler(Component),
    Space(f32),
    Target(Place, BoxStyle),
    /// Shows the page of a target. The number is reduced to one that exists.
    Reference(Place, BoxStyle, usize),
}

/// What the text is in.
#[derive(Clone, Copy, Debug)]
enum Place {
    Paragraph,
    Heading,
    Box,
    BoxEnd,
    Absolute,
    Cell,
    Item,
}

/// A document in which each target has a text that starts with its id, such as
/// `target-3 is here`, and each reference says `target-3 is on page 7.` and has
/// the id `reference`.
pub fn referring_document() -> impl Strategy<Value = Document> {
    let section = (vec(piece(), 1..14), vec(piece(), 0..4));
    (vec(section, 1..4), vec(any::<bool>(), 1..12)).prop_map(|(sections, first_pages)| {
        let pieces = sections
            .iter()
            .flat_map(|(children, layer)| children.iter().chain(layer));
        let is_target = |piece: &&Piece| matches!(piece, Piece::Target(..));
        let mut builder = Builder {
            target_count: pieces.filter(is_target).count(),
            targets_so_far: 0,
        };
        // Pages before the first number make it likely that some have two digits.
        let empty_page = |section: Section, _| section.child(space(200.0));
        let start = first_pages.iter().fold(page(), empty_page);
        let document = Document::new().section(start);
        sections
            .into_iter()
            .fold(document, |document, (children, layer)| {
                let children = children.into_iter().map(|piece| builder.build(piece));
                let section = children.fold(page(), Section::child);
                let layer = layer.into_iter().map(|piece| builder.build(piece));
                let layer = layer.fold(document::Layer::new("layer"), document::Layer::child);
                let footer = builder.reference_to(0);
                document.section(section.layer(layer).footer(footer))
            })
    })
}

fn page() -> Section {
    Section::new(PageSize::new(pt(200.0), pt(240.0))).margin(pt(20.0))
}

fn space(height: f32) -> Component {
    let line = Divider::vertical().thickness(pt(1.0));
    line.height(pt(height)).into()
}

fn piece() -> impl Strategy<Value = Piece> {
    let place = || {
        select(vec![
            Place::Paragraph,
            Place::Heading,
            Place::Box,
            Place::BoxEnd,
            Place::Absolute,
            Place::Cell,
            Place::Item,
        ])
    };
    prop_oneof![
        1 => flowing().prop_map(Piece::Filler),
        2 => (1.0..240.0_f32).prop_map(Piece::Space),
        3 => (place(), text_box()).prop_map(|(place, style)| Piece::Target(place, style)),
        3 => (place(), text_box(), 0..100_usize)
            .prop_map(|(place, style, index)| Piece::Reference(place, style, index)),
    ]
}

/// Many widths, so that some texts need another line for a longer number.
fn text_box() -> impl Strategy<Value = BoxStyle> {
    let rarely = || prop::bool::weighted(0.15);
    (40.0..160.0_f32, 0.0..12.0_f32, rarely(), rarely(), rarely()).prop_map(
        |(width, padding, before, keep_together, keep_with_next)| {
            let mut style = Container::new()
                .width(pt(width))
                .padding(pt(padding))
                .break_before(before)
                .keep_together(keep_together)
                .style;
            style.breaks.keep_with_next = keep_with_next;
            style
        },
    )
}

struct Builder {
    target_count: usize,
    targets_so_far: usize,
}

impl Builder {
    fn build(&mut self, piece: Piece) -> Component {
        match piece {
            Piece::Filler(component) => component,
            Piece::Space(height) => space(height),
            Piece::Target(place, mut style) => {
                let id = format!("target-{}", self.targets_so_far);
                self.targets_so_far += 1;
                let text = Paragraph::new(format!("{id} is here and goes on for some lines"));
                style.id = Some(id);
                put(text, place, style)
            }
            Piece::Reference(place, mut style, index) => {
                style.id = Some("reference".to_owned());
                put(self.reference_to(index), place, style)
            }
        }
    }

    fn reference_to(&self, index: usize) -> Paragraph {
        let id = format!("target-{}", index % self.target_count.max(1));
        Paragraph::new(format!("{id} is on page "))
            .span(Span::page_of(id))
            .span(".")
    }
}

fn put(text: Paragraph, place: Place, style: BoxStyle) -> Component {
    let in_box = |style: BoxStyle| Container {
        style,
        ..Container::column().child(text.clone())
    };
    match place {
        Place::Paragraph => {
            let mut content = text.content;
            content.box_style = style;
            Paragraph { content }.into()
        }
        Place::Heading => {
            let mut content = text.content;
            content.box_style = style;
            Heading {
                content,
                ..Heading::default()
            }
            .into()
        }
        Place::Box => in_box(style).into(),
        Place::BoxEnd => in_box(style)
            .height(pt(180.0))
            .justify(document::Justify::End)
            .into(),
        Place::Absolute => in_box(style).position(Position::Absolute).into(),
        Place::Cell => Table::new().row(Row::new([in_box(style)])).into(),
        Place::Item => List::new([ListItem::new(in_box(style))]).into(),
    }
}
