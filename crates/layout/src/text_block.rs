//! Prepares text components for measuring and painting.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use document::{
    Bookmarks, Color, HeadingLevel, Length, Link, ReadingDirection, SpanContent, TextAlign,
    TextBlock, TextStyle, pt,
};
use images::Image;
use text::{
    Decoration, FontFace, FontMetrics, FontStyle, Fonts, Line, LineRun, ShapedText, TextError,
    TextOptions, TextProblem, TextSize, TextSpan,
};

use crate::geometry::require_valid;
use crate::link::LinkTargets;
use crate::numbering::Numbering;
use crate::paint::{PaintedBookmark, PaintedLine, PaintedLink, PaintedRun, PaintedText};
use crate::tags::{TagId, TagKind, Tags};
use crate::{LayoutError, Rect};

/// Pieces of text that are closer than this belong together.
const TOUCHING: f32 = 0.01;

/// Shown for the page of a component that does not exist.
const UNKNOWN_PAGE: &str = "?";

/// The size of 16 CSS pixels.
const DEFAULT_SIZE: Length = pt(12.0);

/// What all text in a document has in common.
#[derive(Clone, Copy)]
pub(crate) struct TextContext<'a> {
    pub(crate) fonts: &'a Fonts,
    pub(crate) style: &'a TextStyle,
    pub(crate) language: Option<&'a str>,
    pub(crate) direction: ReadingDirection,
    /// The number of the page, for components that repeat on every page. Screen
    /// readers skip them.
    pub(crate) repeated: Option<usize>,
    pub(crate) numbering: &'a Numbering,
    pub(crate) links: &'a LinkTargets<'a>,
    pub(crate) images: &'a BTreeMap<String, Image>,
    pub(crate) bookmarks: Bookmarks,
}

/// What text takes over from the components around it.
#[derive(Clone, Copy)]
pub(crate) struct Inherited<'s> {
    pub(crate) style: &'s TextStyle,
    pub(crate) align: TextAlign,
}

/// Text that can still be laid out at any width.
pub(crate) struct PreparedText<'a> {
    shaped: ShapedText<'a>,
    looks: TextLooks,
    /// The latest result, because the layout engine asks for the same width repeatedly.
    measured: Option<(f32, TextSize)>,
}

/// What is needed to paint text once its lines are known.
#[derive(Clone)]
pub(crate) struct TextLooks {
    text: Arc<str>,
    spans: Vec<SpanPaint>,
    align: TextAlign,
    pub(crate) tag: Option<TagId>,
    pub(crate) links: Vec<TextLink>,
    /// The rank in the outline, if the text is a heading that belongs there.
    pub(crate) bookmark: Option<HeadingLevel>,
}

#[derive(Clone)]
pub(crate) struct TextLink {
    target: Link,
    /// The text of the link.
    description: String,
    tag: TagId,
}

/// A line with its position on the page.
pub(crate) struct PlacedLine {
    pub(crate) line: Line,
    pub(crate) x: f32,
    pub(crate) top: f32,
}

/// The parts of a style that matter only when painting.
#[derive(Clone, Copy)]
struct SpanPaint {
    color: Color,
    /// Already multiplied by the font size.
    underline: Option<Decoration>,
    strikethrough: Option<Decoration>,
    /// The place of the link in [`TextLooks::links`].
    link: Option<usize>,
}

/// How wide a text may become.
#[derive(Clone, Copy)]
pub(crate) enum WidthLimit {
    Exact(f32),
    /// Every word on its own line.
    Narrowest,
    /// No line breaks except forced ones.
    Unlimited,
}

impl<'a> PreparedText<'a> {
    pub(crate) fn paragraph(
        block: &TextBlock,
        inherited: Inherited<'_>,
        context: TextContext<'a>,
        tags: &mut Tags,
        tag: Option<TagId>,
    ) -> Result<Self, LayoutError> {
        let style = block.style.clone().or(inherited.style);
        Self::new(block, &style, inherited.align, context, tags, tag)
    }

    pub(crate) fn heading(
        block: &TextBlock,
        level: HeadingLevel,
        inherited: Inherited<'_>,
        context: TextContext<'a>,
        tags: &mut Tags,
        tag: Option<TagId>,
    ) -> Result<Self, LayoutError> {
        let base_size = inherited.style.size.unwrap_or(DEFAULT_SIZE);
        let heading_style = TextStyle {
            size: Some(base_size * heading_scale(level)),
            bold: Some(true),
            ..TextStyle::default()
        };
        let style = block.style.clone().or(&heading_style).or(inherited.style);
        let mut heading = Self::new(block, &style, inherited.align, context, tags, tag)?;
        let belongs_to_outline =
            context.repeated.is_none() && context.bookmarks == Bookmarks::FromHeadings;
        heading.looks.bookmark = belongs_to_outline.then_some(level);
        Ok(heading)
    }

    fn new(
        block: &TextBlock,
        style: &TextStyle,
        align: TextAlign,
        context: TextContext<'a>,
        tags: &mut Tags,
        tag: Option<TagId>,
    ) -> Result<Self, LayoutError> {
        if let Some(factor) = block.line_height {
            require_valid("line height", pt(factor))?;
        }
        let styles: Vec<TextStyle> = block
            .spans
            .iter()
            .map(|span| span.style.clone().or(style))
            .collect();
        for style in &styles {
            require_valid("font size", size_of(style))?;
        }

        let texts = block
            .spans
            .iter()
            .map(|span| resolve_text(&span.content, context))
            .collect::<Result<Vec<_>, _>>()?;
        let spans: Vec<TextSpan> = texts
            .iter()
            .zip(&styles)
            .map(|(text, style)| text_span(text, style))
            .collect();
        let options = TextOptions {
            language: context.language,
            line_height: block.line_height,
            is_right_to_left: context.direction == ReadingDirection::RightToLeft,
        };
        let shaped = ShapedText::new(&spans, context.fonts, options)?;
        let (links, links_of_spans) = find_links(block, &texts, context.links, tags, tag);
        let paints = styles
            .iter()
            .zip(links_of_spans)
            .enumerate()
            .map(|(index, (style, link))| {
                let face = shaped
                    .span_font(index)
                    .and_then(|font| context.fonts.face(font));
                SpanPaint {
                    link,
                    ..span_paint(style, face.map(FontFace::metrics))
                }
            })
            .collect();
        Ok(Self {
            looks: TextLooks {
                text: shaped.text().into(),
                spans: paints,
                align: block.align.unwrap_or(align),
                tag,
                links,
                bookmark: None,
            },
            shaped,
            measured: None,
        })
    }

    pub(crate) fn problems(&self) -> &[TextProblem] {
        self.shaped.problems()
    }

    #[allow(clippy::float_cmp)]
    pub(crate) fn measure(&mut self, limit: WidthLimit) -> TextSize {
        let max_width = match limit {
            WidthLimit::Exact(width) => width,
            WidthLimit::Narrowest => self.shaped.min_width(),
            WidthLimit::Unlimited => f32::INFINITY,
        };
        match self.measured {
            Some((width, size)) if width == max_width => size,
            _ => {
                let size = self.shaped.measure(max_width);
                self.measured = Some((max_width, size));
                size
            }
        }
    }

    /// Settles on a width and drops everything that is not needed for painting.
    pub(crate) fn finish(self, width: f32) -> Result<(Vec<Line>, TextLooks), TextError> {
        Ok((self.shaped.lines(width)?, self.looks))
    }
}

impl TextLooks {
    /// Paints lines that belong to the same page.
    pub(crate) fn paint(&self, lines: Vec<PlacedLine>, width: f32) -> PaintedText {
        let mut runs = Vec::with_capacity(lines.iter().map(|placed| placed.line.runs.len()).sum());
        let mut decorations = Vec::new();
        let mut links = Vec::new();
        for PlacedLine { mut line, x, top } in lines {
            let x = x + self.align_line(&mut line, width);
            let baseline = top + line.above;
            decorations.extend(self.decorations(&line, x, baseline));
            links.extend(self.link_areas(&line, x, top));
            runs.extend(
                line.runs
                    .into_iter()
                    .map(|run| self.painted_run(run, x, baseline)),
            );
        }
        PaintedText {
            tag: self.tag,
            text: Arc::clone(&self.text),
            runs,
            decorations,
            links,
        }
    }

    /// Returns the distance from the left edge of the area to the line.
    fn align_line(&self, line: &mut Line, width: f32) -> f32 {
        let free = (width - line.width).max(0.0);
        let start = if line.is_right_to_left { free } else { 0.0 };
        match self.align {
            TextAlign::Start => start,
            TextAlign::End => free - start,
            TextAlign::Left => 0.0,
            TextAlign::Center => free / 2.0,
            TextAlign::Right => free,
            TextAlign::Justify if line.ends_paragraph => start,
            TextAlign::Justify => {
                line.justify(&self.text, width);
                let left_over = (width - line.width).max(0.0);
                if line.is_right_to_left {
                    left_over
                } else {
                    0.0
                }
            }
        }
    }

    fn painted_run(&self, run: LineRun, x: f32, baseline: f32) -> PaintedRun {
        PaintedRun {
            font: run.font,
            size: run.size,
            color: self.spans[run.span].color,
            link: self.link_of(run.span).map(|link| link.tag),
            x: x + run.x,
            baseline,
            range: run.range,
            glyphs: run.glyphs,
        }
    }

    /// Copies on other pages are not read again and lead nowhere.
    pub(crate) fn remove_tags(&mut self) {
        self.tag = None;
        self.links.clear();
        self.bookmark = None;
    }

    /// The entry for the outline when the text starts at `y`.
    pub(crate) fn bookmark_at(&self, y: f32) -> Option<PaintedBookmark> {
        let level = self.bookmark?;
        let words: Vec<&str> = self.text.split_whitespace().collect();
        (!words.is_empty()).then(|| PaintedBookmark {
            level,
            title: words.join(" "),
            y,
        })
    }

    fn link_of(&self, span: usize) -> Option<&TextLink> {
        self.links.get(self.spans[span].link?)
    }

    fn link_areas(&self, line: &Line, x: f32, top: f32) -> Vec<PaintedLink> {
        if self.links.is_empty() {
            return Vec::new();
        }
        let mut areas: Vec<PaintedLink> = Vec::new();
        for (span, extent) in span_extents(line) {
            let Some(link) = self.link_of(span) else {
                continue;
            };
            let end = x + extent.end;
            match areas.last_mut() {
                Some(last)
                    if last.tag == link.tag && x + extent.start - last.rect.right() < TOUCHING =>
                {
                    last.rect.width = end - last.rect.x;
                }
                _ => areas.push(PaintedLink {
                    rect: Rect {
                        x: x + extent.start,
                        y: top,
                        width: extent.end - extent.start,
                        height: line.height(),
                    },
                    target: link.target.clone(),
                    description: link.description.clone(),
                    tag: link.tag,
                }),
            }
        }
        areas
    }

    /// Underlines and strikethroughs of one line. Their position comes from the
    /// font that was asked for, so they stay level when another font fills in.
    fn decorations(&self, line: &Line, x: f32, baseline: f32) -> Vec<PaintedLine> {
        let mut painted = Vec::new();
        for (span, extent) in span_extents(line) {
            let paint = self.spans[span];
            for decoration in [paint.underline, paint.strikethrough].into_iter().flatten() {
                painted.push(PaintedLine {
                    rect: Rect {
                        x: x + extent.start,
                        y: baseline - decoration.offset,
                        width: extent.end - extent.start,
                        height: decoration.thickness,
                    },
                    color: paint.color,
                });
            }
        }
        painted
    }
}

/// Lists the links of a text and which one each span belongs to.
///
/// Spans next to each other that lead to the same place are one link.
fn find_links(
    block: &TextBlock,
    texts: &[Cow<'_, str>],
    targets: &LinkTargets<'_>,
    tags: &mut Tags,
    tag: Option<TagId>,
) -> (Vec<TextLink>, Vec<Option<usize>>) {
    let mut links: Vec<TextLink> = Vec::new();
    let mut previous: Option<&Link> = None;
    let mut links_of_spans = Vec::with_capacity(texts.len());
    for (span, text) in block.spans.iter().zip(texts) {
        let link = span.link.as_deref().or(block.box_style.link.as_deref());
        let link = link.filter(|link| targets.can_open(link));
        if let Some(target) = link {
            if previous != link {
                links.push(TextLink {
                    target: target.clone(),
                    description: String::new(),
                    tag: tags.add(TagKind::Link, tag),
                });
            }
            if let Some(last) = links.last_mut() {
                last.description.push_str(text);
            }
        }
        links_of_spans.push(link.map(|_| links.len() - 1));
        previous = link;
    }
    (links, links_of_spans)
}

/// The left and right edge of each span on a line, joined where its runs touch.
fn span_extents(line: &Line) -> Vec<(usize, Range<f32>)> {
    let mut runs: Vec<&LineRun> = line
        .runs
        .iter()
        .filter(|run| !run.is_trailing_space)
        .collect();
    runs.sort_by(|a, b| a.x.total_cmp(&b.x));

    let mut extents: Vec<(usize, Range<f32>)> = Vec::new();
    for run in runs {
        let end = run.x + run.width();
        match extents.last_mut() {
            Some((span, extent)) if *span == run.span && run.x - extent.end < TOUCHING => {
                extent.end = end;
            }
            _ => extents.push((run.span, run.x..end)),
        }
    }
    extents
}

/// The sizes browsers use, relative to the text of the document.
const fn heading_scale(level: HeadingLevel) -> f32 {
    match level {
        HeadingLevel::One => 2.0,
        HeadingLevel::Two => 1.5,
        HeadingLevel::Three => 1.17,
        HeadingLevel::Four => 1.0,
        HeadingLevel::Five => 0.83,
        HeadingLevel::Six => 0.67,
    }
}

pub(crate) fn size_of(style: &TextStyle) -> Length {
    style.size.unwrap_or(DEFAULT_SIZE)
}

fn resolve_text<'s>(
    content: &'s SpanContent,
    context: TextContext<'_>,
) -> Result<Cow<'s, str>, LayoutError> {
    let number = match content {
        SpanContent::Text(text) => return Ok(Cow::Borrowed(text)),
        SpanContent::PageNumber => context.repeated.ok_or(LayoutError::PageNumberInContent)?,
        SpanContent::PageCount => context.numbering.page_count(),
        SpanContent::PageOf(id) if context.links.is_numbered(id) => context.numbering.page_of(id),
        SpanContent::PageOf(_) => return Ok(Cow::Borrowed(UNKNOWN_PAGE)),
    };
    Ok(Cow::Owned(number.to_string()))
}

fn text_span<'a>(text: &'a str, style: &'a TextStyle) -> TextSpan<'a> {
    TextSpan {
        text,
        family: style.family.as_deref(),
        style: FontStyle::new(style.bold.unwrap_or(false), style.italic.unwrap_or(false)),
        size: size_of(style).points(),
    }
}

fn span_paint(style: &TextStyle, metrics: Option<&FontMetrics>) -> SpanPaint {
    let size = size_of(style).points();
    let scaled = |is_enabled: Option<bool>, line_of: fn(&FontMetrics) -> Decoration| {
        let line = metrics
            .filter(|_| is_enabled.unwrap_or(false))
            .map(line_of)?;
        Some(Decoration {
            offset: line.offset * size,
            thickness: line.thickness * size,
        })
    };
    SpanPaint {
        color: style.color.unwrap_or(Color::BLACK),
        link: None,
        underline: scaled(style.underline, |metrics| metrics.underline),
        strikethrough: scaled(style.strikethrough, |metrics| metrics.strikethrough),
    }
}
