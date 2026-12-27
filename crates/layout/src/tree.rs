//! Measures components with Taffy as if the page had no end.

use document::{BoxStyle, Component, Container, Position};
use taffy::{
    AvailableSpace, Baselines, Display, LayoutInput, LayoutOutput, NodeId, Style, TaffyTree,
    compute_leaf_layout, style_helpers,
};
use text::{Line, TextError};

use crate::LayoutError;
use crate::style::{box_style, container_style};
use crate::text_block::{PreparedText, TextContext, WidthLimit};

/// A component with its place on an endless page. Positions are in points from
/// the top left corner of the content.
pub(crate) struct Block<'a> {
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
}

pub(crate) struct TextLines<'a> {
    pub(crate) text: PreparedText<'a>,
    pub(crate) lines: Vec<Line>,
    /// The top of each line, on the same scale as [`Block::y`].
    pub(crate) tops: Vec<f32>,
    pub(crate) x: f32,
    pub(crate) width: f32,
}

impl Block<'_> {
    pub(crate) fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub(crate) fn is_out_of_flow(&self) -> bool {
        self.style.position == Position::Absolute
    }
}

/// The space that components are laid out in. The height is what percentages and
/// absolute positions refer to. Content can be taller.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    pub(crate) width: f32,
    pub(crate) height: Option<f32>,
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
) -> Result<Measured<'a>, LayoutError> {
    let mut builder = TreeBuilder {
        tree: TaffyTree::with_capacity(components.len() + 1),
        context,
    };
    let nodes = builder.add_all(components)?;
    let root = builder.add_root(room, &nodes)?;
    builder.compute(root, room)?;
    Ok(Measured {
        height: builder.tree.layout(root)?.size.height,
        blocks: builder.collect(components, root, Origin::default(), Origin::default())?,
    })
}

#[derive(Clone, Copy, Default)]
struct Origin {
    x: f32,
    y: f32,
}

struct TreeBuilder<'a> {
    tree: TaffyTree<Option<PreparedText<'a>>>,
    context: TextContext<'a>,
}

impl<'a> TreeBuilder<'a> {
    fn add_root(&mut self, room: Room, children: &[NodeId]) -> Result<NodeId, LayoutError> {
        let style = Style {
            display: Display::Block,
            size: taffy::Size {
                width: style_helpers::length(room.width),
                height: room
                    .height
                    .map_or(taffy::Dimension::auto(), taffy::Dimension::length),
            },
            ..Style::default()
        };
        Ok(self.tree.new_with_children(style, children)?)
    }

    fn add_all(&mut self, components: &'a [Component]) -> Result<Vec<NodeId>, LayoutError> {
        components
            .iter()
            .map(|component| match component {
                Component::Container(container) => self.add_container(container),
                Component::Heading(heading) => {
                    let text =
                        PreparedText::heading(&heading.content, heading.level, self.context)?;
                    self.add_text(&heading.content.box_style, text)
                }
                Component::Paragraph(paragraph) => {
                    let text = PreparedText::paragraph(&paragraph.content, self.context)?;
                    self.add_text(&paragraph.content.box_style, text)
                }
            })
            .collect()
    }

    fn add_container(&mut self, container: &'a Container) -> Result<NodeId, LayoutError> {
        let style = container_style(container)?;
        let children = self.add_all(&container.children)?;
        Ok(self.tree.new_with_children(style, &children)?)
    }

    fn add_text(
        &mut self,
        style: &BoxStyle,
        text: PreparedText<'a>,
    ) -> Result<NodeId, LayoutError> {
        Ok(self
            .tree
            .new_leaf_with_context(box_style(style)?, Some(text))?)
    }

    fn compute(&mut self, root: NodeId, room: Room) -> Result<(), LayoutError> {
        let available = taffy::Size {
            width: AvailableSpace::Definite(room.width),
            height: AvailableSpace::MaxContent,
        };
        let mut failure = None;
        self.tree.disable_rounding();
        self.tree
            .compute_layout_with_measure(root, available, |input, _, text, style| {
                measure_leaf(input, style, text.and_then(Option::as_mut), &mut failure)
            })?;
        failure.map_or(Ok(()), |error| Err(error.into()))
    }

    /// Reads the results. Absolute components are placed relative to `positioned`,
    /// the nearest surrounding component that is not static.
    fn collect(
        &mut self,
        components: &'a [Component],
        parent: NodeId,
        parent_origin: Origin,
        positioned: Origin,
    ) -> Result<Vec<Block<'a>>, LayoutError> {
        components
            .iter()
            .enumerate()
            .map(|(index, component)| {
                let node = self.tree.child_at_index(parent, index)?;
                let style = component.box_style();
                let base = match style.position {
                    Position::Absolute => positioned,
                    Position::Static | Position::Relative => parent_origin,
                };
                let layout = *self.tree.layout(node)?;
                let origin = Origin {
                    x: base.x + layout.location.x,
                    y: base.y + layout.location.y,
                };
                let content = match component {
                    Component::Container(container) => {
                        let positioned = match style.position {
                            Position::Static => positioned,
                            Position::Relative | Position::Absolute => origin,
                        };
                        let children =
                            self.collect(&container.children, node, origin, positioned)?;
                        BlockContent::Children(children)
                    }
                    Component::Heading(_) | Component::Paragraph(_) => {
                        self.collect_text(node, &layout, origin)?
                    }
                };
                Ok(Block {
                    style,
                    x: origin.x,
                    y: origin.y,
                    width: layout.size.width,
                    height: layout.size.height,
                    old_y: origin.y,
                    old_bottom: origin.y + layout.size.height,
                    content,
                })
            })
            .collect()
    }

    fn collect_text(
        &mut self,
        node: NodeId,
        layout: &taffy::Layout,
        origin: Origin,
    ) -> Result<BlockContent<'a>, LayoutError> {
        let Some(mut text) = self.tree.get_node_context_mut(node).and_then(Option::take) else {
            return Ok(BlockContent::Children(Vec::new()));
        };
        let edges = layout.padding + layout.border;
        let width = layout.size.width - edges.left - edges.right;
        let lines = text.take_lines(width)?;
        let tops = lines
            .iter()
            .scan(origin.y + edges.top, |next, line| {
                let top = *next;
                *next += line.height();
                Some(top)
            })
            .collect();
        Ok(BlockContent::Text(Box::new(TextLines {
            text,
            lines,
            tops,
            x: origin.x + edges.left,
            width,
        })))
    }
}

fn measure_leaf(
    input: LayoutInput,
    style: &Style,
    text: Option<&mut PreparedText<'_>>,
    failure: &mut Option<TextError>,
) -> LayoutOutput {
    let mut baseline = None;
    let mut output = compute_leaf_layout(
        input,
        style,
        |_, _| 0.0,
        |_, available| {
            let Some(text) = text else {
                return taffy::Size::ZERO;
            };
            let limit = match available.width {
                AvailableSpace::Definite(width) => WidthLimit::Exact(width),
                AvailableSpace::MinContent => WidthLimit::Narrowest,
                AvailableSpace::MaxContent => WidthLimit::Unlimited,
            };
            match text.measure(limit) {
                Ok(measured) => {
                    baseline = measured.first_baseline;
                    taffy::Size {
                        width: measured.width,
                        height: measured.height,
                    }
                }
                Err(error) => {
                    *failure = Some(error);
                    taffy::Size::ZERO
                }
            }
        },
    );
    output.baselines = Baselines::from_first(baseline.map(|baseline| {
        let points = |edge: taffy::LengthPercentage| edge.into_raw().value();
        baseline + points(style.padding.top) + points(style.border.top)
    }));
    output
}
