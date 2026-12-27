//! Measures and positions components with Taffy.

use document::{Border, BoxStyle, Color, Component, Container, Corners, Length};
use taffy::{AvailableSpace, Dimension, Display, NodeId, Style, TaffyTree, style_helpers};

use crate::geometry::require_valid;
use crate::paint::{PaintItem, PaintedBorder, PaintedBox, Radii};
use crate::{LayoutError, Rect};

/// Places components from top to bottom inside `area`.
pub(crate) fn place(children: &[Component], area: Rect) -> Result<Vec<PaintItem>, LayoutError> {
    let mut flow = Flow {
        tree: TaffyTree::with_capacity(children.len() + 1),
        items: Vec::new(),
    };
    let nodes = flow.add_all(children)?;
    let root_style = Style {
        display: Display::Block,
        size: taffy::Size {
            width: style_helpers::length(area.width),
            height: style_helpers::auto(),
        },
        ..Style::default()
    };
    let root = flow.tree.new_with_children(root_style, &nodes)?;
    let available = taffy::Size {
        width: AvailableSpace::Definite(area.width),
        height: AvailableSpace::Definite(area.height),
    };
    flow.tree.disable_rounding();
    flow.tree.compute_layout(root, available)?;
    flow.paint_children(children, root, area.x, area.y)?;
    Ok(flow.items)
}

struct Flow {
    tree: TaffyTree,
    items: Vec<PaintItem>,
}

impl Flow {
    fn add_all(&mut self, components: &[Component]) -> Result<Vec<NodeId>, LayoutError> {
        components
            .iter()
            .map(|component| match component {
                Component::Container(container) => self.add_container(container),
            })
            .collect()
    }

    fn add_container(&mut self, container: &Container) -> Result<NodeId, LayoutError> {
        let style = taffy_style(&container.style)?;
        let children = self.add_all(&container.children)?;
        Ok(self.tree.new_with_children(style, &children)?)
    }

    fn paint_children(
        &mut self,
        components: &[Component],
        parent: NodeId,
        x: f32,
        y: f32,
    ) -> Result<(), LayoutError> {
        for (index, component) in components.iter().enumerate() {
            let node = self.tree.child_at_index(parent, index)?;
            let layout = self.tree.layout(node)?;
            let rect = Rect {
                x: x + layout.location.x,
                y: y + layout.location.y,
                width: layout.size.width,
                height: layout.size.height,
            };
            match component {
                Component::Container(container) => {
                    self.items
                        .extend(painted_box(&container.style, rect).map(PaintItem::Box));
                    self.paint_children(&container.children, node, rect.x, rect.y)?;
                }
            }
        }
        Ok(())
    }
}

fn taffy_style(style: &BoxStyle) -> Result<Style, LayoutError> {
    let border = style.border.map_or(Length::ZERO, |border| border.width);
    require_valid("border width", border)?;
    require_valid_radius(style.radius)?;

    Ok(Style {
        display: Display::Block,
        size: taffy::Size {
            width: dimension("width", style.width)?,
            height: dimension("height", style.height)?,
        },
        border: style_helpers::length(border.points()),
        ..Style::default()
    })
}

fn dimension(property: &'static str, length: Option<Length>) -> Result<Dimension, LayoutError> {
    let Some(length) = length else {
        return Ok(Dimension::auto());
    };
    require_valid(property, length)?;
    Ok(Dimension::length(length.points()))
}

fn require_valid_radius(radius: Corners) -> Result<(), LayoutError> {
    [
        radius.top_left,
        radius.top_right,
        radius.bottom_right,
        radius.bottom_left,
    ]
    .into_iter()
    .try_for_each(|length| require_valid("corner radius", length))
}

/// Returns nothing when the box has no visible part.
fn painted_box(style: &BoxStyle, rect: Rect) -> Option<PaintedBox> {
    let background = style.background.and_then(Color::if_visible);
    let border = style.border.and_then(painted_border);
    let has_area = rect.width > 0.0 && rect.height > 0.0;

    (has_area && (background.is_some() || border.is_some())).then(|| PaintedBox {
        rect,
        radii: radii(style.radius).fitted_to(rect),
        background,
        border,
    })
}

fn painted_border(border: Border) -> Option<PaintedBorder> {
    let color = border.color.if_visible()?;
    let width = border.width.points();
    (width > 0.0).then_some(PaintedBorder { width, color })
}

fn radii(corners: Corners) -> Radii {
    Radii {
        top_left: corners.top_left.points(),
        top_right: corners.top_right.points(),
        bottom_right: corners.bottom_right.points(),
        bottom_left: corners.bottom_left.points(),
    }
}
