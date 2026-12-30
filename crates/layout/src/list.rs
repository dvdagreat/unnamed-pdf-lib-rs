//! Puts bullets and numbers in front of list items.
//!
//! A marker belongs to the first line of its item, so both move to the next
//! page together.

use document::{
    Color, Component, Heading, List, ListMarker, Paragraph, Position, ReadingDirection,
    SpanContent, TextAlign, TextBlock, TextStyle,
};
use text::{Line, is_right_to_left};

use crate::geometry::require_valid;
use crate::paint::{PaintItem, PaintedBorder, PaintedBox, Radii};
use crate::prepare::{Around, Leaf, Preparer};
use crate::tags::{ListNumbering, TagId, TagKind};
use crate::text_block::{Inherited, PlacedLine, PreparedText, TextLooks, size_of};
use crate::tree::{Block, BlockContent};
use crate::{LayoutError, Rect};

/// Sizes of bullets as parts of the font size.
const BULLET_SIZE: f32 = 0.35;
const BULLET_HEIGHT: f32 = 0.32;
const CIRCLE_LINE: f32 = 0.06;

/// An invisible character that puts the dot on the left side of a number.
const RIGHT_TO_LEFT: char = '\u{200F}';

/// Space between a marker and the text as a part of the font size.
const GAP: f32 = 0.5;
const SMALLEST_INDENT: f32 = 1.25;

/// The markers of a list, one for each item.
pub(crate) struct PreparedList {
    pub(crate) markers: Vec<Option<Marker>>,
    pub(crate) indent: f32,
    /// Whether markers are on the right side.
    pub(crate) is_reversed: bool,
}

#[derive(Clone)]
pub(crate) struct Marker {
    shape: MarkerShape,
    width: f32,
    /// Distance from the text.
    gap: f32,
    /// Distance from the top of a line down to its baseline.
    ascent: f32,
    /// The height of a line.
    height: f32,
    /// The left edge once the item has a place.
    x: f32,
}

#[derive(Clone)]
enum MarkerShape {
    Text { line: Line, looks: TextLooks },
    Bullet { bullet: Bullet, color: Color },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bullet {
    Disc,
    Circle,
    Square,
}

impl<'a> Preparer<'a, '_, '_> {
    /// Adds the list and then the content of its items to `leaves`.
    pub(crate) fn prepare_list(
        &mut self,
        list: &'a List,
        around: Around<'a, '_>,
        leaves: &mut Vec<Leaf<'a>>,
    ) -> Result<(), LayoutError> {
        require_valid("gap", list.gap)?;
        let text_style = list.text_style.clone().or(around.text.style);
        let marker_style = list.marker_style.clone().or(&text_style);
        let depth = around.list_depth;
        let numbering = numbering_of(&list.marker, depth);
        let list_tag = self.add_tag(TagKind::List(numbering), around.tag);

        let mut contents = list.items.iter().flat_map(|item| &item.content.children);
        let first = contents.find_map(first_text);
        let is_reversed = self.context.direction == ReadingDirection::RightToLeft
            || is_right_to_left(first.unwrap_or_default());

        let place = leaves.len();
        leaves.push(Leaf::List(PreparedList {
            markers: Vec::new(),
            indent: 0.0,
            is_reversed,
        }));

        let mut markers = Vec::with_capacity(list.items.len());
        for (index, item) in (0..).zip(&list.items) {
            let number = list.start.saturating_add(index);
            let item_tag = self.add_tag(TagKind::ListItem, list_tag);
            let marker = item.marker.as_ref().unwrap_or(&list.marker);
            let marker = match (bullet_of(marker, depth), label_of(marker, number)) {
                (Some(bullet), _) => Some(self.prepare_bullet(bullet, &marker_style)?),
                (None, Some(label)) => {
                    let label = if is_reversed {
                        format!("{RIGHT_TO_LEFT}{label}")
                    } else {
                        label
                    };
                    Some(self.prepare_label(label, &marker_style, item_tag)?)
                }
                (None, None) => None,
            };
            markers.push(marker);
            let inside = Around {
                element: item.content.style.id.as_deref().or(around.element),
                text: Inherited {
                    style: &text_style,
                    ..around.text
                },
                tag: self.add_tag(TagKind::ListBody, item_tag),
                list_depth: depth + 1,
                depth: around.depth,
            };
            let inside = self.link(&item.content.style, inside);
            self.prepare_container(&item.content, inside, leaves)?;
        }

        let widest = markers
            .iter()
            .flatten()
            .map(|marker| marker.width + marker.gap)
            .fold(0.0, f32::max);
        let indent = match list.indent {
            Some(indent) => {
                require_valid("indent", indent)?;
                indent.points()
            }
            None if widest > 0.0 => widest.max(size_of(&marker_style).points() * SMALLEST_INDENT),
            None => 0.0,
        };
        leaves[place] = Leaf::List(PreparedList {
            markers,
            indent,
            is_reversed,
        });
        Ok(())
    }

    fn prepare_bullet(&mut self, bullet: Bullet, style: &TextStyle) -> Result<Marker, LayoutError> {
        // A bullet is not text, but it needs to know how tall a line is.
        let (line, _) = self.single_line(" ".to_owned(), style, None)?;
        let size = size_of(style).points();
        Ok(Marker {
            shape: MarkerShape::Bullet {
                bullet,
                color: style.color.unwrap_or(Color::BLACK),
            },
            width: size * BULLET_SIZE,
            gap: size * GAP,
            ascent: line.above,
            height: line.height(),
            x: 0.0,
        })
    }

    fn prepare_label(
        &mut self,
        label: String,
        style: &TextStyle,
        item_tag: Option<TagId>,
    ) -> Result<Marker, LayoutError> {
        let tag = self.add_tag(TagKind::ListLabel, item_tag);
        let (line, looks) = self.single_line(label, style, tag)?;
        Ok(Marker {
            width: line.width,
            gap: size_of(style).points() * GAP,
            ascent: line.above,
            height: line.height(),
            x: 0.0,
            shape: MarkerShape::Text { line, looks },
        })
    }

    fn single_line(
        &mut self,
        text: String,
        style: &TextStyle,
        tag: Option<TagId>,
    ) -> Result<(Line, TextLooks), LayoutError> {
        let text = TextBlock {
            spans: vec![text.into()],
            ..TextBlock::default()
        };
        let inherited = Inherited {
            style,
            align: TextAlign::Left,
        };
        let prepared =
            PreparedText::paragraph(&text, inherited, self.context, self.findings.tags, tag)?;
        let (lines, looks) = prepared.finish(f32::INFINITY)?;
        Ok((lines.into_iter().next().unwrap_or_default(), looks))
    }
}

impl PreparedList {
    /// The height that an item without text needs for its marker.
    pub(crate) fn marker_height(&self, index: usize) -> f32 {
        let marker = self.markers.get(index).and_then(Option::as_ref);
        marker.map_or(0.0, Marker::height)
    }

    /// Gives markers to the first lines of the items.
    pub(crate) fn attach_to(self, items: &mut [Block<'_>]) {
        for (item, marker) in items.iter_mut().zip(self.markers) {
            let Some(mut marker) = marker else {
                continue;
            };
            marker.x = if self.is_reversed {
                item.right() - self.indent + marker.gap
            } else {
                item.x + self.indent - marker.gap - marker.width
            };
            attach(marker, item);
        }
    }
}

/// Gives the marker to the text that the item starts with, or else to the item.
fn attach(marker: Marker, item: &mut Block<'_>) {
    if starts_with_line(item) {
        attach_to_line(marker, item);
    } else {
        item.markers.push(marker);
    }
}

fn starts_with_line(block: &Block<'_>) -> bool {
    match &block.content {
        BlockContent::Children(children) => {
            let first = children.iter().find(|child| !child.is_out_of_flow());
            first.is_some_and(starts_with_line)
        }
        _ => block.first_line().is_some(),
    }
}

fn attach_to_line(marker: Marker, block: &mut Block<'_>) {
    if let BlockContent::Children(children) = &mut block.content
        && let Some(first) = children.iter_mut().find(|child| !child.is_out_of_flow())
    {
        attach_to_line(marker, first);
    } else {
        block.markers.push(marker);
    }
}

impl Marker {
    /// Copies on other pages are not read again.
    pub(crate) fn remove_tag(&mut self) {
        if let MarkerShape::Text { looks, .. } = &mut self.shape {
            looks.remove_tags();
        }
    }

    /// Paints the marker beside a line. `top` is where the line starts.
    pub(crate) fn paint(self, content_x: f32, baseline: f32) -> PaintItem {
        let x = content_x + self.x;
        match self.shape {
            MarkerShape::Text { line, looks } => {
                let placed = PlacedLine {
                    top: baseline - line.above,
                    line,
                    x,
                };
                PaintItem::Text(looks.paint(vec![placed], self.width))
            }
            MarkerShape::Bullet { bullet, color } => {
                PaintItem::Box(paint_bullet(bullet, color, x, baseline, self.width))
            }
        }
    }

    pub(crate) const fn ascent(&self) -> f32 {
        self.ascent
    }

    pub(crate) const fn height(&self) -> f32 {
        self.height
    }
}

fn paint_bullet(bullet: Bullet, color: Color, x: f32, baseline: f32, width: f32) -> PaintedBox {
    let size = width / BULLET_SIZE;
    let center = baseline - size * BULLET_HEIGHT;
    let rect = Rect {
        x,
        y: center - width / 2.0,
        width,
        height: width,
    };
    let radius = if bullet == Bullet::Square {
        0.0
    } else {
        width / 2.0
    };
    PaintedBox {
        rect,
        visible: None,
        radii: Radii {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        },
        background: (bullet != Bullet::Circle).then_some(color),
        border: (bullet == Bullet::Circle).then_some(PaintedBorder {
            width: size * CIRCLE_LINE,
            color,
        }),
    }
}

/// Whether the marker of an item is beside a line of text.
pub(crate) fn starts_with_text(components: &[Component]) -> bool {
    let mut in_flow = components
        .iter()
        .filter(|component| component.box_style().position != Position::Absolute);
    match in_flow.next() {
        Some(
            Component::Heading(Heading { content, .. })
            | Component::Paragraph(Paragraph { content }),
        ) => content
            .spans
            .iter()
            .any(|span| !matches!(&span.content, SpanContent::Text(text) if text.is_empty())),
        Some(Component::Container(container)) => starts_with_text(&container.children),
        Some(Component::List(list)) => list
            .items
            .first()
            .is_some_and(|item| starts_with_text(&item.content.children)),
        _ => false,
    }
}

/// Finds the text that decides on which side the markers are.
fn first_text(component: &Component) -> Option<&str> {
    match component {
        Component::Heading(Heading { content, .. })
        | Component::Paragraph(Paragraph { content }) => {
            content.spans.iter().find_map(|span| match &span.content {
                SpanContent::Text(text) if !text.trim().is_empty() => Some(text.as_str()),
                _ => None,
            })
        }
        _ => component.children().into_iter().find_map(first_text),
    }
}

const fn bullet_of(marker: &ListMarker, depth: usize) -> Option<Bullet> {
    match marker {
        ListMarker::Bullet => Some(match depth {
            0 => Bullet::Disc,
            1 => Bullet::Circle,
            _ => Bullet::Square,
        }),
        ListMarker::Disc => Some(Bullet::Disc),
        ListMarker::Circle => Some(Bullet::Circle),
        ListMarker::Square => Some(Bullet::Square),
        _ => None,
    }
}

const fn numbering_of(marker: &ListMarker, depth: usize) -> ListNumbering {
    match marker {
        ListMarker::Bullet | ListMarker::Disc | ListMarker::Circle | ListMarker::Square => {
            match bullet_of(marker, depth) {
                Some(Bullet::Circle) => ListNumbering::Circle,
                Some(Bullet::Square) => ListNumbering::Square,
                _ => ListNumbering::Disc,
            }
        }
        ListMarker::Number => ListNumbering::Decimal,
        ListMarker::LowerLetter => ListNumbering::LowerLetter,
        ListMarker::UpperLetter => ListNumbering::UpperLetter,
        ListMarker::LowerRoman => ListNumbering::LowerRoman,
        ListMarker::UpperRoman => ListNumbering::UpperRoman,
        ListMarker::Text(_) | ListMarker::None => ListNumbering::None,
    }
}

fn label_of(marker: &ListMarker, number: u32) -> Option<String> {
    Some(match marker {
        ListMarker::Number => format!("{number}."),
        ListMarker::LowerLetter => format!("{}.", letters(number)),
        ListMarker::UpperLetter => format!("{}.", letters(number).to_uppercase()),
        ListMarker::LowerRoman => format!("{}.", roman(number).to_lowercase()),
        ListMarker::UpperRoman => format!("{}.", roman(number)),
        ListMarker::Text(text) => text.replace(is_line_end, " "),
        _ => return None,
    })
}

/// Markers have only one line.
fn is_line_end(character: char) -> bool {
    matches!(
        character,
        '\n' | '\r' | '\u{B}' | '\u{C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// 1 is a, 26 is z and 27 is aa. There is no letter for 0.
fn letters(number: u32) -> String {
    if number == 0 {
        return "0".to_owned();
    }
    let mut rest = number;
    let mut letters = Vec::new();
    while rest > 0 {
        rest -= 1;
        let letter = u8::try_from(rest % 26).unwrap_or_default();
        letters.push(char::from(b'a' + letter));
        rest /= 26;
    }
    letters.iter().rev().collect()
}

/// Numbers without a common Roman form stay as they are.
fn roman(number: u32) -> String {
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    if !(1..4000).contains(&number) {
        return number.to_string();
    }
    let mut rest = number;
    let mut numeral = String::new();
    for (value, letters) in NUMERALS {
        while rest >= value {
            numeral.push_str(letters);
            rest -= value;
        }
    }
    numeral
}

#[cfg(test)]
mod tests {
    use super::{letters, roman};

    #[test]
    fn letters_continue_after_z() {
        let written = [1, 26, 27, 52, 53, 702, 703].map(letters);
        assert_eq!(written, ["a", "z", "aa", "az", "ba", "zz", "aaa"]);
    }

    #[test]
    fn letters_can_be_read_back() {
        for number in (1..20_000).chain([u32::MAX - 1, u32::MAX]) {
            let read = letters(number)
                .bytes()
                .fold(0, |value, letter| value * 26 + u64::from(letter - b'a') + 1);
            assert_eq!(read, u64::from(number));
        }
    }

    #[test]
    fn roman_numerals_can_be_read_back() {
        let value_of = |letter| match letter {
            'M' => 1000,
            'D' => 500,
            'C' => 100,
            'L' => 50,
            'X' => 10,
            'V' => 5,
            _ => 1,
        };
        for number in 1..4000 {
            // A smaller letter before a larger one is subtracted.
            let (read, _) =
                roman(number)
                    .chars()
                    .rev()
                    .map(value_of)
                    .fold((0, 0), |(sum, last), value| {
                        let sum = if value < last {
                            sum - value
                        } else {
                            sum + value
                        };
                        (sum, value)
                    });
            assert_eq!(read, number);
        }
    }

    #[test]
    fn roman_numerals_subtract() {
        let written = [1, 4, 9, 14, 40, 1994, 2026, 3999].map(roman);
        assert_eq!(
            written,
            [
                "I",
                "IV",
                "IX",
                "XIV",
                "XL",
                "MCMXCIV",
                "MMXXVI",
                "MMMCMXCIX"
            ]
        );
        assert_eq!([0, 4000].map(roman), ["0", "4000"]);
    }
}
