//! Headers, footers and watermarks, which appear on every page.

use document::{Align, Component, Container, Justify, SpanContent, TextBlock, Watermark, pt};

use crate::canvas::Canvas;
use crate::page::{PageFrame, SectionPages};
use crate::text_block::{PageNumbers, TextContext};
use crate::tree::{Findings, Room, measure};
use crate::{LayoutError, PaintItem, Rect, RotatedItems};

/// Page numbers of this length are assumed when measuring, before the real count is known.
const PLACEHOLDER: PageNumbers = PageNumbers {
    current: 8888,
    count: 8888,
};

pub(crate) fn repeated_height(
    component: &Component,
    width: f32,
    context: TextContext<'_>,
    findings: &mut Findings<'_>,
) -> Result<f32, LayoutError> {
    let room = Room {
        width,
        height: None,
    };
    let context = TextContext {
        repeated: Some(PLACEHOLDER),
        ..context
    };
    Ok(measure(std::slice::from_ref(component), room, context, findings)?.height)
}

/// The repeated components of one section, from bottom to top.
pub(crate) struct RepeatedItems<'a> {
    parts: Vec<RepeatedPart<'a>>,
    context: TextContext<'a>,
}

struct RepeatedPart<'a> {
    content: RepeatedContent<'a>,
    /// Kept when the part looks the same on every page.
    drawn: Option<Vec<PaintItem>>,
    is_constant: bool,
}

enum RepeatedContent<'a> {
    Watermark {
        /// Fills the page and centers the components of the watermark.
        page: Box<Component>,
        degrees: f32,
        area: Rect,
    },
    /// A component that is centered vertically in its area.
    Margin {
        component: &'a Component,
        area: Rect,
    },
}

impl<'a> RepeatedItems<'a> {
    pub(crate) fn new(
        watermark: Option<&'a Watermark>,
        section: &SectionPages<'a>,
        context: TextContext<'a>,
    ) -> Self {
        let frame = &section.frame;
        let margins = [
            (section.header, frame.header),
            (section.footer, frame.footer),
        ];
        let mut parts: Vec<RepeatedPart> = watermark
            .map(|watermark| RepeatedPart::watermark(watermark, frame))
            .into_iter()
            .collect();
        parts.extend(margins.into_iter().filter_map(|(component, area)| {
            component.map(|component| RepeatedPart::margin(component, area))
        }));
        Self { parts, context }
    }

    pub(crate) fn on_page(
        &mut self,
        numbers: PageNumbers,
        findings: &mut Findings<'_>,
    ) -> Result<Vec<PaintItem>, LayoutError> {
        let context = TextContext {
            repeated: Some(numbers),
            ..self.context
        };
        let mut items = Vec::new();
        for part in &mut self.parts {
            if let Some(drawn) = &part.drawn {
                items.extend(drawn.iter().cloned());
                continue;
            }
            let drawn = part.content.draw(context, findings)?;
            if part.is_constant {
                part.drawn = Some(drawn.clone());
            }
            items.extend(drawn);
        }
        Ok(items)
    }
}

impl<'a> RepeatedPart<'a> {
    fn watermark(watermark: &Watermark, frame: &PageFrame) -> Self {
        let area = Rect::covering(frame.size);
        let mut page = Container::column()
            .justify(Justify::Center)
            .align(Align::Center)
            .width(pt(area.width))
            .height(pt(area.height));
        page.children.clone_from(&watermark.children);
        Self {
            is_constant: !watermark.children.iter().any(has_page_number),
            content: RepeatedContent::Watermark {
                page: Box::new(page.into()),
                degrees: watermark.degrees,
                area,
            },
            drawn: None,
        }
    }

    fn margin(component: &'a Component, area: Rect) -> Self {
        Self {
            is_constant: !has_page_number(component),
            content: RepeatedContent::Margin { component, area },
            drawn: None,
        }
    }
}

impl RepeatedContent<'_> {
    fn draw(
        &self,
        context: TextContext<'_>,
        findings: &mut Findings<'_>,
    ) -> Result<Vec<PaintItem>, LayoutError> {
        match self {
            Self::Watermark {
                page,
                degrees,
                area,
            } => {
                let room = Room {
                    width: area.width,
                    height: Some(area.height),
                };
                let blocks =
                    measure(std::slice::from_ref(page.as_ref()), room, context, findings)?.blocks;
                let mut canvas = Canvas::single(*area);
                canvas.paint(&blocks)?;
                Ok(vec![PaintItem::Rotated(RotatedItems {
                    degrees: *degrees,
                    center_x: area.width / 2.0,
                    center_y: area.height / 2.0,
                    items: canvas.into_items(),
                })])
            }
            Self::Margin { component, area } => {
                let room = Room {
                    width: area.width,
                    height: None,
                };
                let measured = measure(std::slice::from_ref(*component), room, context, findings)?;
                let origin = Rect {
                    y: area.y + (area.height - measured.height) / 2.0,
                    ..*area
                };
                let mut canvas = Canvas::single(origin);
                canvas.paint(&measured.blocks)?;
                Ok(canvas.into_items())
            }
        }
    }
}

fn has_page_number(component: &Component) -> bool {
    let in_text = |text: &TextBlock| {
        text.spans
            .iter()
            .any(|span| !matches!(span.content, SpanContent::Text(_)))
    };
    match component {
        Component::Container(container) => container.children.iter().any(has_page_number),
        Component::Heading(heading) => in_text(&heading.content),
        Component::Paragraph(paragraph) => in_text(&paragraph.content),
        Component::Picture(_) => false,
        Component::Table(table) => table
            .header
            .iter()
            .chain(&table.rows)
            .flat_map(|row| &row.cells)
            .flat_map(|cell| &cell.content.children)
            .any(has_page_number),
    }
}
