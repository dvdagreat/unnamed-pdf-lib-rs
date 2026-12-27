//! Measures and positions components with Taffy.

use document::{Border, BoxStyle, Color, Component, Container, Corners, Length};
use taffy::{
    AvailableSpace, Dimension, Display, NodeId, Style, TaffyTree, compute_leaf_layout,
    style_helpers,
};
use text::TextError;

use crate::geometry::require_valid;
use crate::paint::{PaintItem, PaintedBorder, PaintedBox, Radii};
use crate::text_block::{PreparedText, TextContext, WidthLimit};
use crate::{LayoutError, Rect};

/// Places components from top to bottom inside `area`.
pub(crate) fn place(
    children: &[Component],
    area: Rect,
    context: TextContext<'_>,
) -> Result<Vec<PaintItem>, LayoutError> {
    let mut flow = Flow {
        tree: TaffyTree::with_capacity(children.len() + 1),
        items: Vec::new(),
        context,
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
    flow.tree.disable_rounding();
    flow.compute(root, area)?;
    flow.paint_children(children, root, area.x, area.y)?;
    Ok(flow.items)
}

struct Flow<'a> {
    tree: TaffyTree<PreparedText<'a>>,
    items: Vec<PaintItem>,
    context: TextContext<'a>,
}

impl<'a> Flow<'a> {
    fn add_all(&mut self, components: &[Component]) -> Result<Vec<NodeId>, LayoutError> {
        components
            .iter()
            .map(|component| match component {
                Component::Container(container) => self.add_container(container),
                Component::Heading(heading) => {
                    let text =
                        PreparedText::heading(&heading.content, heading.level, self.context)?;
                    self.add_text(text)
                }
                Component::Paragraph(paragraph) => {
                    let text = PreparedText::paragraph(&paragraph.content, self.context)?;
                    self.add_text(text)
                }
            })
            .collect()
    }

    fn add_container(&mut self, container: &Container) -> Result<NodeId, LayoutError> {
        let style = taffy_style(&container.style)?;
        let children = self.add_all(&container.children)?;
        Ok(self.tree.new_with_children(style, &children)?)
    }

    fn compute(&mut self, root: NodeId, area: Rect) -> Result<(), LayoutError> {
        let available = taffy::Size {
            width: AvailableSpace::Definite(area.width),
            height: AvailableSpace::Definite(area.height),
        };
        let mut failure = None;
        self.tree
            .compute_layout_with_measure(root, available, |input, _, text, style| {
                compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, available| match text {
                        Some(text) => measure_text(text, known, available, &mut failure),
                        None => taffy::Size::ZERO,
                    },
                )
            })?;
        failure.map_or(Ok(()), |error| Err(error.into()))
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
                Component::Heading(_) | Component::Paragraph(_) => self.paint_text(node, rect)?,
            }
        }
        Ok(())
    }

    fn add_text(&mut self, text: PreparedText<'a>) -> Result<NodeId, LayoutError> {
        Ok(self.tree.new_leaf_with_context(Style::default(), text)?)
    }

    fn paint_text(&mut self, node: NodeId, rect: Rect) -> Result<(), LayoutError> {
        if let Some(text) = self.tree.get_node_context_mut(node) {
            self.items.extend(text.paint(rect)?.map(PaintItem::Text));
        }
        Ok(())
    }
}

fn measure_text(
    text: &mut PreparedText<'_>,
    known: taffy::Size<Option<f32>>,
    available: taffy::Size<AvailableSpace>,
    failure: &mut Option<TextError>,
) -> taffy::Size<f32> {
    let limit = match (known.width, available.width) {
        (Some(width), _) | (None, AvailableSpace::Definite(width)) => WidthLimit::Exact(width),
        (None, AvailableSpace::MinContent) => WidthLimit::Narrowest,
        (None, AvailableSpace::MaxContent) => WidthLimit::Unlimited,
    };
    match text.measure(limit) {
        Ok((width, height)) => taffy::Size {
            width: known.width.unwrap_or(width),
            height: known.height.unwrap_or(height),
        },
        Err(error) => {
            *failure = Some(error);
            taffy::Size::ZERO
        }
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
