//! Measures and places components with Taffy as if the page had no end.

use document::{Component, Container};
use taffy::{
    AvailableSpace, Baselines, LayoutInput, LayoutOutput, NodeId, Style, TaffyTree,
    TraversePartialTree, compute_leaf_layout,
};
use text::TextSize;

use crate::LayoutError;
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
    leaves: &mut impl Iterator<Item = Leaf<'a>>,
) -> Result<Vec<NodeId>, LayoutError> {
    components
        .iter()
        .map(|component| {
            if let Component::Container(container) = component {
                return add_container(tree, container, container_style(container)?, leaves);
            }
            let mut style = box_style(component.box_style())?;
            if let Component::Picture(picture) = component {
                keep_proportions(&mut style, picture);
            }
            Ok(tree.new_leaf_with_context(style, leaves.next())?)
        })
        .collect()
}

pub(crate) fn add_container<'a>(
    tree: &mut Tree<'a>,
    container: &'a Container,
    style: Style,
    leaves: &mut impl Iterator<Item = Leaf<'a>>,
) -> Result<NodeId, LayoutError> {
    let children = add_nodes(tree, &container.children, leaves)?;
    Ok(tree.new_with_children(style, &children)?)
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
                AvailableSpace::Definite(width) => WidthLimit::Exact(width),
                AvailableSpace::MinContent => WidthLimit::Narrowest,
                AvailableSpace::MaxContent => WidthLimit::Unlimited,
            };
            if let Some(leaf) = leaf {
                size = match leaf {
                    Leaf::Text(text) => text.measure(limit),
                    Leaf::Picture(picture) => picture.measure(limit),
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
