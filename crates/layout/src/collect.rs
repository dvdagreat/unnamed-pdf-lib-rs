//! Reads where the layout engine placed the components.

use document::{BoxStyle, Component, Container, List, Position};
use taffy::NodeId;

use crate::nodes::Tree;
use crate::pages::tolerance_at;
use crate::paint::Radii;
use crate::picture::{PlacedPicture, PreparedPicture};
use crate::prepare::Leaf;
use crate::problem::ProblemKind;
use crate::text_block::PreparedText;
use crate::tree::{Block, BlockContent, Findings, TextLines};
use crate::{LayoutError, Rect};

/// Where blocks are placed.
#[derive(Clone, Copy, Default)]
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

/// Takes leaves out of a tree and turns them into blocks.
pub(crate) struct Collector<'a, 't, 'f> {
    pub(crate) tree: &'t mut Tree<'a>,
    pub(crate) findings: &'t mut Findings<'f>,
}

impl<'a> Collector<'a, '_, '_> {
    pub(crate) fn collect(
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
                    Component::Divider(divider) => {
                        self.collect_block(&divider.style, node, around, |_, _, _| {
                            Ok(BlockContent::Divider(divider))
                        })
                    }
                    Component::List(list) => self.collect_list(list, node, around),
                    _ => {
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
        self.collect_block(&container.style, node, around, |collector, node, inside| {
            let children = collector.collect(&container.children, node, inside)?;
            Ok(BlockContent::Children(children))
        })
    }

    fn collect_list(
        &mut self,
        list: &'a List,
        node: NodeId,
        around: Surroundings<'a>,
    ) -> Result<Block<'a>, LayoutError> {
        self.collect_block(&list.style, node, around, |collector, node, inside| {
            let context = collector.tree.get_node_context_mut(node);
            let prepared = context.and_then(Option::take);
            let mut items = list
                .items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let node = collector.tree.child_at_index(node, index)?;
                    collector.collect_container(&item.content, node, inside)
                })
                .collect::<Result<Vec<_>, LayoutError>>()?;
            if let Some(Leaf::List(prepared)) = prepared {
                prepared.attach_to(&mut items);
            }
            Ok(BlockContent::Children(items))
        })
    }

    /// Reports components that are wider than the space for all of them.
    pub(crate) fn report_wide_blocks(&mut self, blocks: &[Block<'_>], width: f32) {
        for block in blocks.iter().filter(|block| !block.is_out_of_flow()) {
            self.report_excess(block.element, block.right(), width, Side::Right);
        }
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
        let is_text = matches!(self.tree.get_node_context(node), Some(Some(Leaf::Text(_))));
        let link = if style.link.is_some() && !is_text {
            self.findings.link_tags.pop_front().flatten()
        } else {
            None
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
            markers: Vec::new(),
            link,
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
        let origin = Origin {
            x: around.origin.x + edges.left,
            y: around.origin.y + edges.top,
        };
        let area = Rect {
            x: origin.x,
            y: origin.y,
            width: (layout.size.width - edges.left - edges.right).max(0.0),
            height: (layout.size.height - edges.top - edges.bottom).max(0.0),
        };
        Ok(
            match self.tree.get_node_context_mut(node).and_then(Option::take) {
                Some(Leaf::Text(text)) => {
                    BlockContent::Text(Box::new(place_lines(*text, origin, area.width)?))
                }
                Some(Leaf::Table(table)) => {
                    let around = Surroundings { origin, ..around };
                    BlockContent::Table(Box::new(table.place(self.findings, around, area.width)?))
                }
                Some(Leaf::Picture(prepared)) => {
                    let outer = Rect {
                        x: around.origin.x,
                        y: around.origin.y,
                        width: layout.size.width,
                        height: layout.size.height,
                    };
                    BlockContent::Picture(place_picture(prepared, area, outer, edges.left))
                }
                Some(Leaf::List(_)) | None => BlockContent::Children(Vec::new()),
            },
        )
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
        if excess > TOLERANCE.max(tolerance_at(limit)) {
            let kind = match side {
                Side::Right => ProblemKind::TooWide { excess },
                Side::Bottom => ProblemKind::TooTall { excess },
            };
            self.findings.problems.add(element, kind);
        }
    }
}

fn place_lines(
    text: PreparedText<'_>,
    origin: Origin,
    width: f32,
) -> Result<TextLines, LayoutError> {
    let (lines, looks) = text.finish(width)?;
    let mut tops = Vec::with_capacity(lines.len());
    let mut next = origin.y;
    for line in &lines {
        tops.push(next);
        next += line.height();
    }
    Ok(TextLines {
        looks,
        lines,
        tops,
        x: origin.x,
        width,
    })
}

fn place_picture(
    prepared: PreparedPicture<'_>,
    area: Rect,
    outer: Rect,
    edge: f32,
) -> PlacedPicture<'_> {
    PlacedPicture {
        radii: Radii::of(prepared.picture.style.radius)
            .fitted_to(outer)
            .inside_border(edge),
        prepared,
        area,
    }
}
