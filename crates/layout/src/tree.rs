//! Components with their places on an endless page.

use std::collections::VecDeque;

use document::{BoxStyle, Color, Component, Dimension, Divider, Position, ReadingDirection};
use taffy::{AvailableSpace, Display, Style, TaffyTree};
use text::Line;

use crate::LayoutError;
use crate::collect::{Collector, Surroundings};
use crate::list::Marker;
use crate::nodes::{add_nodes, compute};
use crate::picture::PlacedPicture;
use crate::prepare::{Around, Preparer};
use crate::problem::Problems;
use crate::style::taffy_direction;
use crate::tags::{TagId, Tags};
use crate::text_block::{TextContext, TextLooks};

/// Positions are in points from the top left corner of the content.
#[derive(Clone)]
pub(crate) struct Block<'a> {
    /// The id of the component or of the nearest one around it.
    pub(crate) element: Option<&'a str>,
    pub(crate) style: &'a BoxStyle,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// Top and bottom before page breaks moved the block.
    pub(crate) old_y: f32,
    pub(crate) old_bottom: f32,
    /// Bullets and numbers beside the first line.
    pub(crate) markers: Vec<Marker>,
    /// The tag of the link, if a click on the block leads somewhere.
    pub(crate) link: Option<TagId>,
    pub(crate) content: BlockContent<'a>,
}

#[derive(Clone)]
pub(crate) enum BlockContent<'a> {
    Children(Vec<Block<'a>>),
    Text(Box<TextLines>),
    Table(Box<TableRows<'a>>),
    Picture(PlacedPicture<'a>),
    Divider(&'a Divider),
}

#[derive(Clone)]
pub(crate) struct TextLines {
    pub(crate) looks: TextLooks,
    pub(crate) lines: Vec<Line>,
    /// The top of each line, on the same scale as [`Block::y`].
    pub(crate) tops: Vec<f32>,
    pub(crate) x: f32,
    pub(crate) width: f32,
}

#[derive(Clone)]
pub(crate) struct TableRows<'a> {
    pub(crate) x: f32,
    pub(crate) width: f32,
    pub(crate) header_count: usize,
    pub(crate) rows: Vec<TableRow<'a>>,
    pub(crate) lines: Option<document::TableLines>,
    /// Where the header rows appear again.
    pub(crate) header_copies: Vec<f32>,
}

#[derive(Clone)]
pub(crate) struct TableRow<'a> {
    pub(crate) top: f32,
    pub(crate) height: f32,
    pub(crate) background: Option<Color>,
    /// The cells that start in this row.
    pub(crate) cells: Vec<Block<'a>>,
    /// Whether a cell reaches into the next row, so both have to stay together.
    pub(crate) joins_next: bool,
}

impl TableRow<'_> {
    pub(crate) fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

impl TableRows<'_> {
    pub(crate) fn header_height(&self) -> f32 {
        self.rows[..self.header_count]
            .iter()
            .map(|row| row.height)
            .sum()
    }

    /// The end of the group of rows that has to stay together from `start`.
    pub(crate) fn group_end(&self, start: usize) -> usize {
        self.rows[start..]
            .iter()
            .position(|row| !row.joins_next)
            .map_or(self.rows.len(), |last| start + last + 1)
    }
}

impl Block<'_> {
    /// The top and the baseline of the first line. Content without lines gives nothing.
    pub(crate) fn first_line(&self) -> Option<(f32, f32)> {
        let BlockContent::Text(text) = &self.content else {
            return None;
        };
        let top = *text.tops.first()?;
        Some((top, top + text.lines.first()?.above))
    }

    pub(crate) fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub(crate) fn right(&self) -> f32 {
        self.x + self.width
    }

    /// Whether the height comes from the distances to the block around it.
    pub(crate) fn is_stretched(&self) -> bool {
        let BoxStyle { inset, height, .. } = self.style;
        inset.top != Dimension::Auto
            && inset.bottom != Dimension::Auto
            && *height == Dimension::Auto
    }

    pub(crate) fn is_out_of_flow(&self) -> bool {
        self.style.position == Position::Absolute
    }
}

impl<'a> BlockContent<'a> {
    /// Where the content ends, without components that are placed separately.
    pub(crate) fn bottom(&self) -> f32 {
        match self {
            Self::Children(children) => furthest(children, Block::bottom),
            Self::Text(text) => match (text.tops.last(), text.lines.last()) {
                (Some(top), Some(line)) => top + line.height(),
                _ => f32::NEG_INFINITY,
            },
            Self::Table(table) => table
                .rows
                .last()
                .map_or(f32::NEG_INFINITY, TableRow::bottom),
            Self::Picture(picture) => picture.area.bottom(),
            Self::Divider(_) => f32::NEG_INFINITY,
        }
    }

    pub(crate) fn right(&self) -> f32 {
        match self {
            Self::Children(children) => furthest(children, Block::right),
            Self::Text(text) => {
                let widest = text.lines.iter().map(|line| line.width);
                text.x + widest.fold(0.0, f32::max)
            }
            Self::Table(table) => table.x + table.width,
            Self::Picture(picture) => picture.area.x + picture.area.width,
            Self::Divider(_) => f32::NEG_INFINITY,
        }
    }

    /// The groups of blocks inside.
    pub(crate) fn groups_mut(&mut self) -> Vec<&mut [Block<'a>]> {
        match self {
            Self::Children(children) => vec![children],
            Self::Text(_) | Self::Picture(_) | Self::Divider(_) => Vec::new(),
            Self::Table(table) => table
                .rows
                .iter_mut()
                .map(|row| row.cells.as_mut_slice())
                .collect(),
        }
    }

    pub(crate) fn groups(&self) -> Vec<&[Block<'a>]> {
        match self {
            Self::Children(children) => vec![children],
            Self::Text(_) | Self::Picture(_) | Self::Divider(_) => Vec::new(),
            Self::Table(table) => table.rows.iter().map(|row| row.cells.as_slice()).collect(),
        }
    }
}

fn furthest<'a>(blocks: &[Block<'a>], edge: impl Fn(&Block<'a>) -> f32) -> f32 {
    blocks
        .iter()
        .filter(|block| !block.is_out_of_flow())
        .map(edge)
        .fold(f32::NEG_INFINITY, f32::max)
}

/// The space that components are laid out in. The height is what percentages and
/// absolute positions refer to. Content can be taller.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    pub(crate) width: f32,
    pub(crate) height: Option<f32>,
}

/// What a layout adds to besides the blocks.
pub(crate) struct Findings<'p> {
    pub(crate) problems: &'p mut Problems,
    pub(crate) tags: &'p mut Tags,
    /// The tags of linked components that are not collected yet, in reading order.
    /// Links that lead nowhere have none.
    pub(crate) link_tags: VecDeque<Option<TagId>>,
}

impl<'p> Findings<'p> {
    pub(crate) fn new(problems: &'p mut Problems, tags: &'p mut Tags) -> Self {
        Self {
            problems,
            tags,
            link_tags: VecDeque::new(),
        }
    }
}

pub(crate) struct Measured<'a> {
    pub(crate) blocks: Vec<Block<'a>>,
    pub(crate) height: f32,
}

/// Places components below each other.
pub(crate) fn measure<'a>(
    components: &'a [Component],
    room: Room,
    context: TextContext<'a>,
    findings: &mut Findings<'_>,
) -> Result<Measured<'a>, LayoutError> {
    let mut leaves = Vec::new();
    let mut preparer = Preparer { context, findings };
    preparer.prepare(components, Around::nothing(context), &mut leaves)?;

    let mut tree = TaffyTree::new();
    let nodes = add_nodes(
        &mut tree,
        components,
        context.direction,
        &mut leaves.into_iter(),
    )?;
    let root = tree.new_with_children(root_style(room, context.direction), &nodes)?;
    compute(&mut tree, root, AvailableSpace::Definite(room.width))?;

    let height = tree.layout(root)?.size.height;
    let mut collector = Collector {
        tree: &mut tree,
        findings,
    };
    let blocks = collector.collect(components, root, Surroundings::default())?;
    collector.report_wide_blocks(&blocks, room.width);
    Ok(Measured { blocks, height })
}

fn root_style(room: Room, direction: ReadingDirection) -> Style {
    let length = taffy::Dimension::length;
    Style {
        display: Display::Block,
        direction: taffy_direction(direction),
        size: taffy::Size {
            width: length(room.width),
            height: room.height.map_or(taffy::Dimension::auto(), length),
        },
        ..Style::default()
    }
}
