//! Measures and places components with Taffy as if the page had no end.

use document::{BoxStyle, Component, Container, Position, TextAlign, TextStyle};
use taffy::{
    AvailableSpace, Baselines, Display, LayoutInput, LayoutOutput, NodeId, Style, TaffyTree,
    compute_leaf_layout, style_helpers,
};

use crate::paint::Radii;
use crate::picture::{PlacedPicture, PreparedPicture, keep_proportions, tag_kind};
use crate::problem::ProblemKind;
use crate::style::{box_style, container_style};
use crate::table::PreparedTable;
use crate::tags::{TagId, TagKind};
use crate::text_block::{Inherited, PreparedText, TextContext, WidthLimit};
use crate::tree::{Block, BlockContent, Findings, Measured, Room, TextLines};
use crate::{LayoutError, Rect};

/// The part of the layout that has content of its own to measure.
pub(crate) enum Leaf<'a> {
    Text(Box<PreparedText<'a>>),
    Table(Box<PreparedTable<'a>>),
    Picture(PreparedPicture<'a>),
}

/// The content of a leaf is taken out when its block is built.
pub(crate) type Tree<'a> = TaffyTree<Option<Leaf<'a>>>;

/// What components take over from the ones around them.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a, 's> {
    /// The id of the nearest component that has one.
    pub(crate) element: Option<&'a str>,
    pub(crate) text: Inherited<'s>,
    pub(crate) tag: Option<TagId>,
}

/// Where blocks are placed.
#[derive(Clone, Copy)]
pub(crate) struct Surroundings<'a> {
    pub(crate) element: Option<&'a str>,
    pub(crate) origin: Origin,
    /// The nearest component that is not static. Absolute ones are placed relative to it.
    pub(crate) positioned: Origin,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Origin {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

#[derive(Clone, Copy)]
enum Side {
    Right,
    Bottom,
}

pub(crate) struct TreeBuilder<'a, 'p, 'f> {
    pub(crate) tree: Tree<'a>,
    pub(crate) context: TextContext<'a>,
    findings: &'p mut Findings<'f>,
}

impl<'a, 'p, 'f> TreeBuilder<'a, 'p, 'f> {
    pub(crate) fn new(context: TextContext<'a>, findings: &'p mut Findings<'f>) -> Self {
        Self {
            tree: TaffyTree::new(),
            context,
            findings,
        }
    }

    pub(crate) fn place(
        mut self,
        components: &'a [Component],
        room: Room,
    ) -> Result<Measured<'a>, LayoutError> {
        let around = Around {
            element: None,
            text: Inherited {
                style: self.context.style,
                align: TextAlign::Start,
            },
            tag: None,
        };
        let nodes = self.add_all(components, around)?;
        let root = self.add_root(room, &nodes)?;
        let available = taffy::Size {
            width: AvailableSpace::Definite(room.width),
            height: AvailableSpace::MaxContent,
        };
        compute(&mut self.tree, root, available)?;

        let height = self.tree.layout(root)?.size.height;
        let surroundings = Surroundings {
            element: None,
            origin: Origin::default(),
            positioned: Origin::default(),
        };
        let blocks = self.collect(components, root, surroundings)?;
        for block in blocks.iter().filter(|block| !block.is_out_of_flow()) {
            self.report_excess(block.element, block.right(), room.width, Side::Right);
        }
        Ok(Measured { blocks, height })
    }

    pub(crate) fn add_tag(&mut self, kind: TagKind, parent: Option<TagId>) -> Option<TagId> {
        self.context
            .repeated
            .is_none()
            .then(|| self.findings.tags.add(kind, parent))
    }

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

    fn add_all(
        &mut self,
        components: &'a [Component],
        around: Around<'a, '_>,
    ) -> Result<Vec<NodeId>, LayoutError> {
        components
            .iter()
            .map(|component| {
                let style = component.box_style();
                let around = Around {
                    element: style.id.as_deref().or(around.element),
                    ..around
                };
                let leaf = match component {
                    Component::Container(container) => {
                        return self.add_container(container, container_style(container)?, around);
                    }
                    Component::Heading(heading) => {
                        let tag = self.add_tag(TagKind::Heading(heading.level), around.tag);
                        Leaf::Text(Box::new(PreparedText::heading(
                            &heading.content,
                            heading.level,
                            around.text,
                            self.context,
                            tag,
                        )?))
                    }
                    Component::Paragraph(paragraph) => {
                        let tag = self.add_tag(TagKind::Paragraph, around.tag);
                        Leaf::Text(Box::new(PreparedText::paragraph(
                            &paragraph.content,
                            around.text,
                            self.context,
                            tag,
                        )?))
                    }
                    Component::Picture(picture) => {
                        let tag = tag_kind(picture).and_then(|kind| self.add_tag(kind, around.tag));
                        Leaf::Picture(PreparedPicture { picture, tag })
                    }
                    Component::Table(table) => {
                        Leaf::Table(Box::new(PreparedTable::new(table, self, around)?))
                    }
                };
                self.add_leaf(style, leaf, around)
            })
            .collect()
    }

    pub(crate) fn add_container(
        &mut self,
        container: &'a Container,
        style: Style,
        around: Around<'a, '_>,
    ) -> Result<NodeId, LayoutError> {
        let own_style;
        let text_style = if container.text_style == TextStyle::default() {
            around.text.style
        } else {
            own_style = container.text_style.clone().or(around.text.style);
            &own_style
        };
        let inside = Around {
            text: Inherited {
                style: text_style,
                align: container.text_align.unwrap_or(around.text.align),
            },
            ..around
        };
        let children = self.add_all(&container.children, inside)?;
        Ok(self.tree.new_with_children(style, &children)?)
    }

    fn add_leaf(
        &mut self,
        style: &BoxStyle,
        leaf: Leaf<'a>,
        around: Around<'a, '_>,
    ) -> Result<NodeId, LayoutError> {
        if let Leaf::Text(text) = &leaf {
            for problem in text.problems() {
                self.findings
                    .problems
                    .add(around.element, problem.clone().into());
            }
        }
        let mut style = box_style(style)?;
        if let Leaf::Picture(prepared) = &leaf {
            keep_proportions(&mut style, prepared.picture);
        }
        Ok(self.tree.new_leaf_with_context(style, Some(leaf))?)
    }

    /// Reads where the layout engine placed the children of `parent`.
    fn collect(
        &mut self,
        components: &'a [Component],
        parent: NodeId,
        around: Surroundings<'a>,
    ) -> Result<Vec<Block<'a>>, LayoutError> {
        components
            .iter()
            .enumerate()
            .map(|(index, component)| {
                let node = self.tree.child_at_index(parent, index)?;
                match component {
                    Component::Container(container) => {
                        self.collect_container(container, node, around)
                    }
                    Component::Heading(_)
                    | Component::Paragraph(_)
                    | Component::Picture(_)
                    | Component::Table(_) => {
                        self.collect_block(component.box_style(), node, around, Self::collect_leaf)
                    }
                }
            })
            .collect()
    }

    pub(crate) fn collect_container(
        &mut self,
        container: &'a Container,
        node: NodeId,
        around: Surroundings<'a>,
    ) -> Result<Block<'a>, LayoutError> {
        self.collect_block(&container.style, node, around, |builder, node, inside| {
            let children = builder.collect(&container.children, node, inside)?;
            Ok(BlockContent::Children(children))
        })
    }

    fn collect_block(
        &mut self,
        style: &'a BoxStyle,
        node: NodeId,
        around: Surroundings<'a>,
        collect_content: impl FnOnce(
            &mut Self,
            NodeId,
            Surroundings<'a>,
        ) -> Result<BlockContent<'a>, LayoutError>,
    ) -> Result<Block<'a>, LayoutError> {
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
        let inside = Surroundings {
            element,
            origin,
            positioned: match style.position {
                Position::Static => around.positioned,
                Position::Relative | Position::Absolute => origin,
            },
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
            content: collect_content(self, node, inside)?,
        };
        self.report_content_outside(&block, &layout);
        Ok(block)
    }

    fn collect_leaf(
        &mut self,
        node: NodeId,
        around: Surroundings<'a>,
    ) -> Result<BlockContent<'a>, LayoutError> {
        let layout = *self.tree.layout(node)?;
        let edges = layout.padding + layout.border;
        let width = layout.size.width - edges.left - edges.right;
        let origin = Origin {
            x: around.origin.x + edges.left,
            y: around.origin.y + edges.top,
        };
        match self.tree.get_node_context_mut(node).and_then(Option::take) {
            Some(Leaf::Text(text)) => Ok(BlockContent::Text(Box::new(place_lines(
                *text, origin, width,
            )?))),
            Some(Leaf::Table(table)) => {
                let around = Surroundings { origin, ..around };
                Ok(BlockContent::Table(Box::new(
                    table.place(self, around, width)?,
                )))
            }
            Some(Leaf::Picture(prepared)) => {
                let outer = Rect {
                    x: around.origin.x,
                    y: around.origin.y,
                    width: layout.size.width,
                    height: layout.size.height,
                };
                let area = Rect {
                    x: origin.x,
                    y: origin.y,
                    width,
                    height: layout.size.height - edges.top - edges.bottom,
                };
                let radii = Radii::of(prepared.picture.style.radius)
                    .fitted_to(outer)
                    .inside_border(edges.left);
                Ok(BlockContent::Picture(PlacedPicture {
                    prepared,
                    area,
                    radii,
                }))
            }
            None => Ok(BlockContent::Children(Vec::new())),
        }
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
            self.findings.problems.add(element, kind);
        }
    }
}

fn place_lines(
    mut text: PreparedText<'_>,
    origin: Origin,
    width: f32,
) -> Result<TextLines<'_>, LayoutError> {
    let lines = text.take_lines(width)?;
    let tops = lines
        .iter()
        .scan(origin.y, |next, line| {
            let top = *next;
            *next += line.height();
            Some(top)
        })
        .collect();
    Ok(TextLines {
        text,
        lines,
        tops,
        x: origin.x,
        width,
    })
}

/// Lays out everything below `root`.
pub(crate) fn compute(
    tree: &mut Tree<'_>,
    root: NodeId,
    available: taffy::Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut failure = None;
    tree.disable_rounding();
    tree.compute_layout_with_measure(root, available, |input, _, leaf, style| {
        measure_leaf(input, style, leaf.and_then(Option::as_mut), &mut failure)
    })?;
    failure.map_or(Ok(()), Err)
}

fn measure_leaf(
    input: LayoutInput,
    style: &Style,
    leaf: Option<&mut Leaf<'_>>,
    failure: &mut Option<LayoutError>,
) -> LayoutOutput {
    let mut baseline = None;
    let mut output = compute_leaf_layout(
        input,
        style,
        |_, _| 0.0,
        |_, available| {
            let limit = match available.width {
                AvailableSpace::Definite(width) => WidthLimit::Exact(width),
                AvailableSpace::MinContent => WidthLimit::Narrowest,
                AvailableSpace::MaxContent => WidthLimit::Unlimited,
            };
            let Some(leaf) = leaf else {
                return taffy::Size::ZERO;
            };
            let measured = match leaf {
                Leaf::Text(text) => text.measure(limit).map_err(LayoutError::from),
                Leaf::Table(table) => table.measure(limit),
                Leaf::Picture(picture) => Ok(picture.measure(limit)),
            };
            match measured {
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
