use std::collections::BTreeSet;

use document::{Color, Edges, pt};
use layout::{Page, PaintItem, PaintedBorder, PaintedBox, Radii, Rect};
use pdf_writer::{Content, Name};

use crate::opacity;
use crate::path::add_rect;

/// Decoration is marked as an artifact so that screen readers skip it.
const ARTIFACT: Name = Name(b"Artifact");

/// The drawing instructions of one page and what they refer to.
pub(crate) struct PageContent {
    pub(crate) instructions: Vec<u8>,
    pub(crate) alphas: BTreeSet<u8>,
}

pub(crate) fn draw_page(page: &Page) -> PageContent {
    let mut painter = Painter {
        content: Content::new(),
        page_height: page.size.height,
        fill: None,
        alpha: u8::MAX,
        alphas: BTreeSet::new(),
    };
    if let Some(color) = page.background {
        painter.draw_background(Rect::covering(page.size), color);
    }
    for item in &page.items {
        painter.draw(item);
    }
    PageContent {
        instructions: painter.content.finish().to_vec(),
        alphas: painter.alphas,
    }
}

/// Ends the background under the middle of an opaque border.
///
/// If both shared an outer edge, viewers would show a thin line of background around the border.
fn background_shape(painted: &PaintedBox) -> (Rect, Radii) {
    match painted.border {
        Some(border) if border.color.is_opaque() => {
            let inset = border.width / 2.0;
            (
                painted.rect.inset(Edges::all(pt(inset))),
                painted.radii.inside_border(inset),
            )
        }
        _ => (painted.rect, painted.radii),
    }
}

struct Painter {
    content: Content,
    page_height: f32,
    fill: Option<Color>,
    alpha: u8,
    alphas: BTreeSet<u8>,
}

impl Painter {
    fn draw(&mut self, item: &PaintItem) {
        match item {
            PaintItem::Box(painted) => self.draw_box(painted),
        }
    }

    fn draw_background(&mut self, rect: Rect, color: Color) {
        self.content.begin_marked_content(ARTIFACT);
        self.fill_rect(rect, Radii::default(), color);
        self.content.end_marked_content();
    }

    fn draw_box(&mut self, painted: &PaintedBox) {
        self.content.begin_marked_content(ARTIFACT);
        if let Some(color) = painted.background {
            let (rect, radii) = background_shape(painted);
            self.fill_rect(rect, radii, color);
        }
        if let Some(border) = painted.border {
            self.fill_border(painted.rect, painted.radii, border);
        }
        self.content.end_marked_content();
    }

    fn fill_rect(&mut self, rect: Rect, radii: Radii, color: Color) {
        self.set_fill(color);
        add_rect(&mut self.content, rect, radii, self.page_height);
        self.content.fill_nonzero();
    }

    /// Fills the area between the outer and inner edge of the border.
    fn fill_border(&mut self, rect: Rect, radii: Radii, border: PaintedBorder) {
        let inner = rect.inset(Edges::all(pt(border.width)));
        self.set_fill(border.color);
        add_rect(&mut self.content, rect, radii, self.page_height);
        if inner.width > 0.0 && inner.height > 0.0 {
            let inner_radii = radii.inside_border(border.width);
            add_rect(&mut self.content, inner, inner_radii, self.page_height);
        }
        self.content.fill_even_odd();
    }

    fn set_fill(&mut self, color: Color) {
        self.set_alpha(color.alpha);
        let color = color.with_alpha(u8::MAX);
        if self.fill == Some(color) {
            return;
        }
        let [red, green, blue] =
            [color.red, color.green, color.blue].map(|channel| f32::from(channel) / 255.0);
        self.content.set_fill_rgb(red, green, blue);
        self.fill = Some(color);
    }

    fn set_alpha(&mut self, alpha: u8) {
        if self.alpha == alpha {
            return;
        }
        opacity::with_name(alpha, |name| {
            self.content.set_parameters(name);
        });
        self.alphas.insert(alpha);
        self.alpha = alpha;
    }
}
