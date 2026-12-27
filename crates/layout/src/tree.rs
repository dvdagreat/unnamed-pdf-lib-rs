//! Measures components with Taffy as if the page had no end.

use document::{BoxStyle, Component, Container, Position};
use taffy::{
    AvailableSpace, Baselines, Display, LayoutInput, LayoutOutput, NodeId, Style, TaffyTree,
    compute_leaf_layout, style_helpers,
};
use text::{Line, TextError};

use crate::LayoutError;
use crate::problem::{ProblemKind, Problems};
use crate::style::{box_style, container_style};
use crate::text_block::{PreparedText, TextContext, WidthLimit};

/// A component with its place on an endless page. Positions are in points from
/// the top left corner of the content.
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

    pub(crate) fn right(&self) -> f32 {
        self.x + self.width
    }

    pub(crate) fn is_out_of_flow(&self) -> bool {
        self.style.position == Position::Absolute
    }
}

impl BlockContent<'_> {
    /// Where the content ends, without components that are placed separately.
    pub(crate) fn bottom(&self) -> f32 {
        match self {
            Self::Children(children) => furthest(children, Block::bottom),
            Self::Text(text) => match (text.tops.last(), text.lines.last()) {
                (Some(top), Some(line)) => top + line.height(),
                _ => f32::NEG_INFINITY,
            },
        }
    }

    fn right(&self) -> f32 {
        match self {
            Self::Children(children) => furthest(children, Block::right),
            Self::Text(text) => {
                let widest = text.lines.iter().map(|line| line.width);
                text.x + widest.fold(0.0, f32::max)
            }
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

pub(crate) struct Measured<'a> {
    pub(crate) blocks: Vec<Block<'a>>,
    pub(crate) height: f32,
}

/// Places components below each other.
pub(crate) fn measure<'a>(
    components: &'a [Component],
    room: Room,
    context: TextContext<'a>,
    problems: &mut Problems,
) -> Result<Measured<'a>, LayoutError> {
    let mut builder = TreeBuilder {
        tree: TaffyTree::with_capacity(components.len() + 1),
        context,
        problems,
    };
    let nodes = builder.add_all(components, None)?;
    let root = builder.add_root(room, &nodes)?;
    builder.compute(root, room)?;
    let height = builder.tree.layout(root)?.size.height;
    let surroundings = Surroundings {
        node: root,
        element: None,
        origin: Origin::default(),
        positioned: Origin::default(),
    };
    let blocks = builder.collect(components, surroundings)?;
    for block in blocks.iter().filter(|block| !block.is_out_of_flow()) {
        builder.report_excess(block.element, block.right(), room.width, Side::Right);
    }
    Ok(Measured { blocks, height })
}

#[derive(Clone, Copy, Default)]
struct Origin {
    x: f32,
    y: f32,
}

/// What surrounds the components that are being read.
#[derive(Clone, Copy)]
struct Surroundings<'a> {
    node: NodeId,
    element: Option<&'a str>,
    origin: Origin,
    /// The nearest component that is not static. Absolute ones are placed relative to it.
    positioned: Origin,
}

#[derive(Clone, Copy)]
enum Side {
    Right,
    Bottom,
}

struct TreeBuilder<'a, 'p> {
    tree: TaffyTree<Option<PreparedText<'a>>>,
    context: TextContext<'a>,
    problems: &'p mut Problems,
}

impl<'a> TreeBuilder<'a, '_> {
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

    /// `around` is the id of the nearest component around these.
    fn add_all(
        &mut self,
        components: &'a [Component],
        around: Option<&'a str>,
    ) -> Result<Vec<NodeId>, LayoutError> {
        components
            .iter()
            .map(|component| {
                let element = component.box_style().id.as_deref().or(around);
                match component {
                    Component::Container(container) => self.add_container(container, element),
                    Component::Heading(heading) => {
                        let text =
                            PreparedText::heading(&heading.content, heading.level, self.context)?;
                        self.add_text(&heading.content.box_style, text, element)
                    }
                    Component::Paragraph(paragraph) => {
                        let text = PreparedText::paragraph(&paragraph.content, self.context)?;
                        self.add_text(&paragraph.content.box_style, text, element)
                    }
                }
            })
            .collect()
    }

    fn add_container(
        &mut self,
        container: &'a Container,
        element: Option<&'a str>,
    ) -> Result<NodeId, LayoutError> {
        let style = container_style(container)?;
        let children = self.add_all(&container.children, element)?;
        Ok(self.tree.new_with_children(style, &children)?)
    }

    fn add_text(
        &mut self,
        style: &BoxStyle,
        text: PreparedText<'a>,
        element: Option<&str>,
    ) -> Result<NodeId, LayoutError> {
        for problem in text.problems() {
            self.problems.add(element, problem.clone().into());
        }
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

    /// Reads where the layout engine placed the components.
    fn collect(
        &mut self,
        components: &'a [Component],
        around: Surroundings<'a>,
    ) -> Result<Vec<Block<'a>>, LayoutError> {
        components
            .iter()
            .enumerate()
            .map(|(index, component)| {
                let node = self.tree.child_at_index(around.node, index)?;
                self.collect_block(component, node, around)
            })
            .collect()
    }

    fn collect_block(
        &mut self,
        component: &'a Component,
        node: NodeId,
        around: Surroundings<'a>,
    ) -> Result<Block<'a>, LayoutError> {
        let style = component.box_style();
        let element = style.id.as_deref().or(around.element);
        let base = match style.position {
            Position::Absolute => around.positioned,
            Position::Static | Position::Relative => around.origin,
        };
        let layout = *self.tree.layout(node)?;
        let origin = Origin {
            x: base.x + layout.location.x,
            y: base.y + layout.location.y,
        };
        let content = match component {
            Component::Container(container) => {
                let inside = Surroundings {
                    node,
                    element,
                    origin,
                    positioned: match style.position {
                        Position::Static => around.positioned,
                        Position::Relative | Position::Absolute => origin,
                    },
                };
                BlockContent::Children(self.collect(&container.children, inside)?)
            }
            Component::Heading(_) | Component::Paragraph(_) => {
                self.collect_text(node, &layout, origin)?
            }
        };
        let block = Block {
            element,
            style,
            x: origin.x,
            y: origin.y,
            width: layout.size.width,
            height: layout.size.height,
            old_y: origin.y,
            old_bottom: origin.y + layout.size.height,
            content,
        };
        self.report_content_outside(&block, &layout);
        Ok(block)
    }

    /// Reports content that reaches past the inner edge of the border.
    fn report_content_outside(&mut self, block: &Block<'_>, layout: &taffy::Layout) {
        let right = block.right() - layout.border.right;
        let bottom = block.bottom() - layout.border.bottom;
        self.report_excess(block.element, block.content.right(), right, Side::Right);
        self.report_excess(block.element, block.content.bottom(), bottom, Side::Bottom);
    }

    fn report_excess(&mut self, element: Option<&str>, reached: f32, limit: f32, side: Side) {
        const TOLERANCE: f32 = 0.05;

        let excess = reached - limit;
        if excess > TOLERANCE {
            let kind = match side {
                Side::Right => ProblemKind::TooWide { excess },
                Side::Bottom => ProblemKind::TooTall { excess },
            };
            self.problems.add(element, kind);
        }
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
