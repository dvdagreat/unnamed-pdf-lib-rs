use std::collections::BTreeSet;

use document::{Color, Edges, pt};
use images::ImageData;
use layout::{
    FadedItems, Page, PaintItem, PaintedBookmark, PaintedBorder, PaintedBox, PaintedDashes,
    PaintedImage, PaintedLink, PaintedRun, PaintedText, Radii, Rect, RotatedItems, TagId,
};
use pdf_writer::types::{ArtifactType, LineCapStyle};
use pdf_writer::{Content, Name, Ref, Str};

use crate::file::SharedObjects;
use crate::font::UNITS_PER_SIZE;
use crate::glyphs::{placed_glyphs, show_run};
use crate::gradients::rgb_of;
use crate::marks::{self, PlacedMark};
use crate::path::add_rect;
use crate::pictures::{self, placement};
use crate::tags::DrawnTag;
use crate::{WriteError, opacity};

const SHORTEST_DASH: f32 = 0.1;

/// Decoration is marked as an artifact so that screen readers skip it.
const ARTIFACT: Name = Name(b"Artifact");

/// The drawing instructions of a page or a group and what they refer to.
#[derive(Default)]
pub(crate) struct PageContent {
    pub(crate) instructions: Vec<u8>,
    pub(crate) alphas: BTreeSet<u8>,
    pub(crate) fonts: BTreeSet<Ref>,
    pub(crate) marks: BTreeSet<Ref>,
    pub(crate) images: BTreeSet<Ref>,
    pub(crate) has_transparent_image: bool,
    /// Parts that are drawn by themselves and then shown as one picture.
    pub(crate) groups: Vec<(Ref, PageContent)>,
    /// The tags in the order they are drawn, which is how the page numbers them.
    pub(crate) tags: Vec<DrawnTag>,
    pub(crate) links: Vec<(pdf_writer::Rect, PaintedLink)>,
    /// The ids of components that links lead to, with their places.
    pub(crate) link_targets: Vec<(String, f32, f32)>,
    /// With their distance from the bottom of the page.
    pub(crate) bookmarks: Vec<(PaintedBookmark, f32)>,
}

impl PageContent {
    pub(crate) fn has_transparency(&self) -> bool {
        !self.alphas.is_empty() || self.has_transparent_image
    }
}

pub(crate) fn draw_page(
    page: &Page,
    shared: &mut SharedObjects<'_>,
) -> Result<PageContent, WriteError> {
    let mut painter = Painter::new(page.size.height);
    if let Some(color) = page.background {
        painter.draw_background(Rect::covering(page.size), color);
    }
    painter.finish(&page.items, shared)
}

pub(crate) fn with_group_name<T>(group: Ref, use_name: impl FnOnce(Name) -> T) -> T {
    use_name(Name(format!("Group{}", group.get()).as_bytes()))
}

pub(crate) fn with_font_name<T>(font: Ref, use_name: impl FnOnce(Name) -> T) -> T {
    use_name(Name(format!("Font{}", font.get()).as_bytes()))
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
    drawn: PageContent,
}

/// What the viewer goes back to after a temporary change.
struct SavedState {
    fill: Option<Color>,
    alpha: u8,
}

impl Painter {
    fn new(page_height: f32) -> Self {
        Self {
            content: Content::new(),
            page_height,
            fill: None,
            alpha: u8::MAX,
            drawn: PageContent::default(),
        }
    }

    fn finish(
        mut self,
        items: &[PaintItem],
        shared: &mut SharedObjects<'_>,
    ) -> Result<PageContent, WriteError> {
        for item in items {
            self.draw_item(item, shared)?;
        }
        self.drawn.instructions = self.content.finish().to_vec();
        Ok(self.drawn)
    }

    fn draw_item(
        &mut self,
        item: &PaintItem,
        shared: &mut SharedObjects<'_>,
    ) -> Result<(), WriteError> {
        match item {
            PaintItem::Box(painted) => self.draw_box(painted),
            PaintItem::Text(painted) => self.draw_text(painted, shared)?,
            PaintItem::Image(painted) => self.draw_image(painted, shared),
            PaintItem::Dashes(painted) => self.draw_dashes(painted),
            PaintItem::Rotated(rotated) => self.draw_rotated(rotated, shared)?,
            PaintItem::Faded(faded) => self.draw_faded(faded, shared)?,
            PaintItem::Link(link) => self.add_link(link),
            PaintItem::Bookmark(bookmark) => {
                let y = self.page_height - bookmark.y;
                self.drawn.bookmarks.push((bookmark.clone(), y));
            }
            PaintItem::LinkTarget { id, x, y } => {
                self.drawn
                    .link_targets
                    .push((id.clone(), *x, self.page_height - y));
            }
        }
        Ok(())
    }

    fn draw_rotated(
        &mut self,
        rotated: &RotatedItems,
        shared: &mut SharedObjects<'_>,
    ) -> Result<(), WriteError> {
        let state = self.save_state();
        let (x, y) = (rotated.center_x, self.page_height - rotated.center_y);
        // PDF turns counterclockwise.
        let (sin, cos) = (-rotated.degrees).to_radians().sin_cos();
        self.content.transform([
            cos,
            sin,
            -sin,
            cos,
            x - x * cos + y * sin,
            y - x * sin - y * cos,
        ]);
        let links = (self.drawn.links.len(), self.drawn.link_targets.len());
        for item in &rotated.items {
            self.draw_item(item, shared)?;
        }
        // Viewers do not turn clickable areas.
        self.drawn.links.truncate(links.0);
        self.drawn.link_targets.truncate(links.1);
        self.restore_state(&state);
        Ok(())
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn draw_faded(
        &mut self,
        faded: &FadedItems,
        shared: &mut SharedObjects<'_>,
    ) -> Result<(), WriteError> {
        let mut group = Self::new(self.page_height).finish(&faded.items, shared)?;
        self.drawn.links.append(&mut group.links);
        self.drawn.link_targets.append(&mut group.link_targets);
        self.drawn.bookmarks.append(&mut group.bookmarks);

        let id = shared.next.bump();
        self.set_alpha((faded.opacity * f32::from(u8::MAX)).round() as u8);
        with_group_name(id, |name| {
            self.content.x_object(name);
        });
        self.drawn.groups.push((id, group));
        Ok(())
    }

    fn save_state(&mut self) -> SavedState {
        self.content.save_state();
        SavedState {
            fill: self.fill,
            alpha: self.alpha,
        }
    }

    fn restore_state(&mut self, state: &SavedState) {
        self.content.restore_state();
        self.fill = state.fill;
        self.alpha = state.alpha;
    }

    fn draw_background(&mut self, rect: Rect, color: Color) {
        self.content.begin_marked_content(ARTIFACT);
        self.fill_rect(rect, Radii::default(), color);
        self.content.end_marked_content();
    }

    fn draw_box(&mut self, painted: &PaintedBox) {
        self.content.begin_marked_content(ARTIFACT);
        let state = painted.visible.map(|visible| {
            let state = self.save_state();
            add_rect(
                &mut self.content,
                visible,
                Radii::default(),
                self.page_height,
            );
            self.content.clip_nonzero().end_path();
            state
        });
        if let Some(color) = painted.background {
            let (rect, radii) = background_shape(painted);
            self.fill_rect(rect, radii, color);
        }
        if let Some(border) = painted.border {
            self.fill_border(painted.rect, painted.radii, border);
        }
        if let Some(state) = state {
            self.restore_state(&state);
        }
        self.content.end_marked_content();
    }

    fn draw_dashes(&mut self, painted: &PaintedDashes) {
        let PaintedDashes {
            rect, dash, gap, ..
        } = *painted;
        let place = self.to_pdf(rect);
        let thickness = if painted.is_vertical {
            rect.width
        } else {
            rect.height
        };
        // A dot is a very short dash whose round ends stick out. PDFium changes
        // the distance between dashes that have no length at all.
        let (inset, on, off) = if painted.is_round {
            (thickness / 2.0, SHORTEST_DASH, dash + gap - SHORTEST_DASH)
        } else {
            (0.0, dash, gap)
        };
        let ([x1, y1], [x2, y2]) = if painted.is_vertical {
            let x = f32::midpoint(place.x1, place.x2);
            ([x, place.y2 - inset], [x, place.y1])
        } else {
            let y = f32::midpoint(place.y1, place.y2);
            ([place.x1 + inset, y], [place.x2, y])
        };

        self.content.begin_marked_content(ARTIFACT);
        let state = self.save_state();
        self.set_alpha(painted.color.alpha);
        let [red, green, blue] = rgb_of(painted.color);
        self.content.set_stroke_rgb(red, green, blue);
        self.content.set_line_width(thickness);
        if painted.is_round {
            self.content.set_line_cap(LineCapStyle::RoundCap);
        }
        self.content.set_dash_pattern([on, off], 0.0);
        self.content.move_to(x1, y1).line_to(x2, y2).stroke();
        self.restore_state(&state);
        self.content.end_marked_content();
    }

    fn draw_text(
        &mut self,
        painted: &PaintedText,
        shared: &mut SharedObjects<'_>,
    ) -> Result<(), WriteError> {
        for runs in painted.runs.chunk_by(|left, right| left.link == right.link) {
            let tag = runs[0].link.or(painted.tag);
            self.begin_tagged(tag, None, shared);
            self.draw_runs(runs, &painted.text, shared)?;
            self.content.end_marked_content();
        }
        for link in &painted.links {
            self.add_link(link);
        }
        if !painted.decorations.is_empty() {
            self.content.begin_marked_content(ARTIFACT);
            for line in &painted.decorations {
                self.fill_rect(line.rect, Radii::default(), line.color);
            }
            self.content.end_marked_content();
        }
        Ok(())
    }

    fn draw_runs(
        &mut self,
        runs: &[PaintedRun],
        text: &str,
        shared: &mut SharedObjects<'_>,
    ) -> Result<(), WriteError> {
        let mut marks = Vec::new();
        self.content.begin_text();
        for run in runs {
            self.set_fill(run.color);
            let baseline = self.page_height - run.baseline;
            if shared.color_fonts.contains(run.font) {
                self.show_color_run(run, text, baseline, shared);
                marks.push(Vec::new());
                continue;
            }
            let font = shared.fonts.get(run.font, &mut shared.next)?;
            self.drawn.fonts.insert(font.reference);
            with_font_name(font.reference, |name| {
                self.content.set_font(name, run.size);
            });
            marks.push(show_run(&mut self.content, font, run, text, baseline));
        }
        self.content.end_text();
        for (run, marks) in runs.iter().zip(marks) {
            self.draw_marks(run, &marks, shared);
        }
        Ok(())
    }

    fn add_link(&mut self, link: &PaintedLink) {
        self.drawn
            .links
            .push((self.to_pdf(link.rect), link.clone()));
    }

    fn show_color_run(
        &mut self,
        run: &PaintedRun,
        text: &str,
        baseline: f32,
        shared: &mut SharedObjects<'_>,
    ) {
        for placed in placed_glyphs(run, text) {
            let glyph =
                shared
                    .color_fonts
                    .glyph_for(run.font, placed.glyph, placed.text, &mut shared.next);
            self.drawn.fonts.insert(glyph.font);
            with_font_name(glyph.font, |name| {
                self.content.set_font(name, run.size);
            });
            self.content
                .set_text_matrix([1.0, 0.0, 0.0, 1.0, placed.x, baseline + placed.rise])
                .show(Str(&[glyph.code]));
        }
    }

    fn draw_image(&mut self, painted: &PaintedImage, shared: &mut SharedObjects<'_>) {
        let id = shared.images.id_for(painted, &mut shared.next);
        self.drawn.images.insert(id);
        self.drawn.has_transparent_image |= match painted.image.data() {
            ImageData::Pixels(pixels) => pixels.alpha.is_some(),
            ImageData::Drawing(_) => true,
        };

        self.begin_tagged(painted.tag, Some(painted.rect), shared);
        let state = self.save_state();
        self.set_alpha(u8::MAX);
        let visible = painted.visible.map(|visible| (visible, Radii::default()));
        for (area, radii) in visible.into_iter().chain(painted.shape) {
            add_rect(&mut self.content, area, radii, self.page_height);
            self.content.clip_nonzero().end_path();
        }
        for matrix in placement(&painted.image, self.to_pdf(painted.rect)) {
            self.content.transform(matrix);
        }
        pictures::with_name(id, |name| {
            self.content.x_object(name);
        });
        self.restore_state(&state);
        self.content.end_marked_content();
    }

    /// PDF measures from the bottom of the page.
    fn to_pdf(&self, rect: Rect) -> pdf_writer::Rect {
        let top = self.page_height - rect.y;
        pdf_writer::Rect::new(rect.x, top - rect.height, rect.x + rect.width, top)
    }

    fn draw_marks(
        &mut self,
        run: &PaintedRun,
        marks: &[PlacedMark],
        shared: &mut SharedObjects<'_>,
    ) {
        let scale = run.size / UNITS_PER_SIZE;
        for mark in marks {
            let shape = shared.marks.id_for(run.font, mark.glyph, &mut shared.next);
            self.drawn.marks.insert(shape);
            self.set_fill(run.color);
            self.content
                .save_state()
                .transform([scale, 0.0, 0.0, scale, mark.x, mark.y]);
            marks::with_name(shape, |name| {
                self.content.x_object(name);
            });
            self.content.restore_state();
        }
    }

    /// Content without a tag repeats on several pages, so screen readers skip it.
    fn begin_tagged(
        &mut self,
        tag: Option<TagId>,
        area: Option<Rect>,
        shared: &mut SharedObjects<'_>,
    ) {
        let Some(tag) = tag else {
            self.content
                .begin_marked_content_with_properties(ARTIFACT)
                .properties()
                .artifact()
                .kind(ArtifactType::Pagination);
            return;
        };
        let marker = i32::try_from(self.drawn.tags.len()).unwrap_or(i32::MAX);
        self.content
            .begin_marked_content_with_properties(shared.tags.role(tag).to_name())
            .properties()
            .identify(marker);
        self.drawn.tags.push(DrawnTag {
            tag,
            area: area.map(|rect| self.to_pdf(rect)),
            order: shared.tags.next_order(),
        });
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
        let [red, green, blue] = rgb_of(color);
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
        self.drawn.alphas.insert(alpha);
        self.alpha = alpha;
    }
}
