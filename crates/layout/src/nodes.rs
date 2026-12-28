//! Measures and places components with Taffy as if the page had no end.

use document::{Component, Container, Dimension, List, ReadingDirection};
use taffy::{
    AvailableSpace, Baselines, Display, FlexDirection, LayoutInput, LayoutOutput, LengthPercentage,
    NodeId, Style, TaffyTree, TraversePartialTree, compute_leaf_layout,
};
use text::TextSize;

use crate::LayoutError;
use crate::divider::set_thickness;
use crate::list::starts_with_text;
use crate::picture::keep_proportions;
use crate::prepare::Leaf;
use crate::style::{box_style, container_style};
use crate::text_block::WidthLimit;

/// Leaves can be taken out again when they are needed elsewhere.
pub(crate) type Tree<'a> = TaffyTree<Option<Leaf<'a>>>;

/// Adds nodes for components. Takes one of `leaves` for each component without children.
pub(crate) fn add_nodes<'a>(
    tree: &mut Tree<'a>,
    components: &'a [Component],
    direction: ReadingDirection,
    leaves: &mut impl Iterator<Item = Leaf<'a>>,
) -> Result<Vec<NodeId>, LayoutError> {
    components
        .iter()
        .map(|component| {
            if let Component::Container(container) = component {
                return add_container(
                    tree,
                    container,
                    container_style(container, direction)?,
                    direction,
                    leaves,
                );
            }
            if let Component::List(list) = component {
                return add_list(tree, list, direction, leaves);
            }
            let mut style = box_style(component.box_style(), direction)?;
            if let Component::Divider(divider) = component {
                set_thickness(&mut style, divider)?;
                return Ok(tree.new_leaf(style)?);
            }
            let leaf = leaves.next();
            if let Some(Leaf::Picture(picture)) = &leaf {
                keep_proportions(&mut style, picture);
            }
            Ok(tree.new_leaf_with_context(style, leaf)?)
        })
        .collect()
}

pub(crate) fn add_container<'a>(
    tree: &mut Tree<'a>,
    container: &'a Container,
    style: Style,
    direction: ReadingDirection,
    leaves: &mut impl Iterator<Item = Leaf<'a>>,
) -> Result<NodeId, LayoutError> {
    let children = add_nodes(tree, &container.children, direction, leaves)?;
    Ok(tree.new_with_children(style, &children)?)
}

fn add_list<'a>(
    tree: &mut Tree<'a>,
    list: &'a List,
    direction: ReadingDirection,
    leaves: &mut impl Iterator<Item = Leaf<'a>>,
) -> Result<NodeId, LayoutError> {
    let leaf = leaves.next();
    let (indent, is_reversed) = match &leaf {
        Some(Leaf::List(prepared)) => (prepared.indent, prepared.is_reversed),
        _ => (0.0, false),
    };
    let mut items = Vec::with_capacity(list.items.len());
    for (index, item) in list.items.iter().enumerate() {
        let mut style = container_style(&item.content, direction)?;
        if let Some(Leaf::List(prepared)) = &leaf
            && item.content.style.min_height == Dimension::Auto
            && !starts_with_text(&item.content.children)
        {
            style.min_size.height =
                taffy::LengthPercentageAuto::length(prepared.marker_height(index));
        }
        let padding = item.content.style.padding;
        if is_reversed {
            style.padding.right = LengthPercentage::length(padding.right.points() + indent);
        } else {
            style.padding.left = LengthPercentage::length(padding.left.points() + indent);
        }
        items.push(add_container(
            tree,
            &item.content,
            style,
            direction,
            leaves,
        )?);
    }
    let style = Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: taffy::Size {
            width: LengthPercentage::length(0.0),
            height: LengthPercentage::length(list.gap.points()),
        },
        ..box_style(&list.style, direction)?
    };
    let node = tree.new_with_children(style, &items)?;
    tree.set_node_context(node, Some(leaf))?;
    Ok(node)
}

/// Takes the leaves back out of the tree, in the order in which they were added.
pub(crate) fn take_leaves<'a>(
    tree: &mut Tree<'a>,
    node: NodeId,
    leaves: &mut Vec<Leaf<'a>>,
) -> Result<(), LayoutError> {
    if let Some(leaf) = tree.get_node_context_mut(node).and_then(Option::take) {
        leaves.push(leaf);
    }
    for index in 0..tree.child_count(node) {
        let child = tree.child_at_index(node, index)?;
        take_leaves(tree, child, leaves)?;
    }
    Ok(())
}

/// Lays out everything below `root`.
pub(crate) fn compute(
    tree: &mut Tree<'_>,
    root: NodeId,
    width: AvailableSpace,
) -> Result<(), LayoutError> {
    let available = taffy::Size {
        width,
        height: AvailableSpace::MaxContent,
    };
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
    let mut size = TextSize::default();
    let mut output = compute_leaf_layout(
        input,
        style,
        |_, _| 0.0,
        |_, available| {
            let limit = match available.width {
                AvailableSpace::Definite(width) => WidthLimit::Exact(width.max(0.0)),
                AvailableSpace::MinContent => WidthLimit::Narrowest,
                AvailableSpace::MaxContent => WidthLimit::Unlimited,
            };
            if let Some(leaf) = leaf {
                size = match leaf {
                    Leaf::Text(text) => text.measure(limit),
                    Leaf::Picture(picture) => picture.measure(limit),
                    Leaf::List(_) => TextSize::default(),
                    Leaf::Table(table) => table.measure(limit).unwrap_or_else(|error| {
                        *failure = Some(error);
                        TextSize::default()
                    }),
                };
            }
            taffy::Size {
                width: size.width,
                height: size.height,
            }
        },
    );
    output.baselines = Baselines::from_first(size.first_baseline.map(|baseline| {
        let points = |edge: taffy::LengthPercentage| edge.into_raw().value();
        baseline + points(style.padding.top) + points(style.border.top)
    }));
    output
}
