//! Components with their places on an endless page.

use document::{BoxStyle, Color, Component, Position};
use text::Line;

use crate::LayoutError;
use crate::builder::TreeBuilder;
use crate::picture::PlacedPicture;
use crate::problem::Problems;
use crate::tags::Tags;
use crate::text_block::{PreparedText, TextContext};

/// Positions are in points from the top left corner of the content.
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
    pub(crate) content: BlockContent<'a>,
}

pub(crate) enum BlockContent<'a> {
    Children(Vec<Block<'a>>),
    Text(Box<TextLines<'a>>),
    Table(Box<TableRows<'a>>),
    Picture(PlacedPicture<'a>),
}

pub(crate) struct TextLines<'a> {
    pub(crate) text: PreparedText<'a>,
    pub(crate) lines: Vec<Line>,
    /// The top of each line, on the same scale as [`Block::y`].
    pub(crate) tops: Vec<f32>,
    pub(crate) x: f32,
    pub(crate) width: f32,
}

pub(crate) struct TableRows<'a> {
    pub(crate) x: f32,
    pub(crate) width: f32,
    pub(crate) header_count: usize,
    pub(crate) rows: Vec<TableRow<'a>>,
    pub(crate) lines: Option<document::TableLines>,
    /// Where the header rows appear again.
    pub(crate) header_copies: Vec<f32>,
}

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
    pub(crate) fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub(crate) fn right(&self) -> f32 {
        self.x + self.width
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
        }
    }

    /// The groups of blocks inside.
    pub(crate) fn groups_mut(&mut self) -> Vec<&mut [Block<'a>]> {
        match self {
            Self::Children(children) => vec![children],
            Self::Text(_) | Self::Picture(_) => Vec::new(),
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
            Self::Text(_) | Self::Picture(_) => Vec::new(),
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
    TreeBuilder::new(context, findings).place(components, room)
}
