//! Prepares text components for measuring and painting.

use std::borrow::Cow;
use std::ops::Range;

use document::{Color, HeadingLevel, Length, SpanContent, TextAlign, TextBlock, TextStyle, pt};
use text::{
    Decoration, FontStyle, Fonts, Line, LineRun, ShapedText, TextError, TextOptions, TextProblem,
    TextSpan,
};

use crate::geometry::require_valid;
use crate::paint::{PaintedLine, PaintedRun, PaintedText};
use crate::tags::TagId;
use crate::{LayoutError, Rect};

/// The size of 16 CSS pixels.
const DEFAULT_SIZE: Length = pt(12.0);

/// What all text in a document has in common.
#[derive(Clone, Copy)]
pub(crate) struct TextContext<'a> {
    pub(crate) fonts: &'a Fonts,
    pub(crate) style: &'a TextStyle,
    pub(crate) language: Option<&'a str>,
    /// Set for components that repeat on every page. Screen readers skip them.
    pub(crate) repeated: Option<PageNumbers>,
}

/// What text takes over from the components around it.
#[derive(Clone, Copy)]
pub(crate) struct Inherited<'s> {
    pub(crate) style: &'s TextStyle,
    pub(crate) align: TextAlign,
}

#[derive(Clone, Copy)]
pub(crate) struct PageNumbers {
    pub(crate) current: usize,
    pub(crate) count: usize,
}

pub(crate) struct PreparedText<'a> {
    fonts: &'a Fonts,
    shaped: ShapedText<'a>,
    spans: Vec<SpanPaint>,
    align: TextAlign,
    tag: Option<TagId>,
    /// The latest result, because the layout engine asks for the same width repeatedly.
    measured: Option<Measured>,
}

struct Measured {
    max_width: f32,
    lines: Vec<Line>,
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
    size: f32,
    underline: bool,
    strikethrough: bool,
}

/// The size of content that is measured by itself.
pub(crate) struct ContentSize {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) first_baseline: Option<f32>,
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
        tag: Option<TagId>,
    ) -> Result<Self, LayoutError> {
        let style = block.style.clone().or(inherited.style);
        Self::new(block, &style, inherited.align, context, tag)
    }

    pub(crate) fn heading(
        block: &TextBlock,
        level: HeadingLevel,
        inherited: Inherited<'_>,
        context: TextContext<'a>,
        tag: Option<TagId>,
    ) -> Result<Self, LayoutError> {
        let base_size = inherited.style.size.unwrap_or(DEFAULT_SIZE);
        let heading_style = TextStyle {
            size: Some(base_size * heading_scale(level)),
            bold: Some(true),
            ..TextStyle::default()
        };
        let style = block.style.clone().or(&heading_style).or(inherited.style);
        Self::new(block, &style, inherited.align, context, tag)
    }

    fn new(
        block: &TextBlock,
        style: &TextStyle,
        align: TextAlign,
        context: TextContext<'a>,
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
            .map(|span| resolve_text(&span.content, context.repeated))
            .collect::<Result<Vec<_>, _>>()?;
        let spans: Vec<TextSpan> = texts
            .iter()
            .zip(&styles)
            .map(|(text, style)| text_span(text, style))
            .collect();
        let options = TextOptions {
            language: context.language,
            line_height: block.line_height,
        };
        Ok(Self {
            fonts: context.fonts,
            shaped: ShapedText::new(&spans, context.fonts, options)?,
            spans: styles.iter().map(span_paint).collect(),
            align: block.align.unwrap_or(align),
            tag,
            measured: None,
        })
    }

    pub(crate) fn problems(&self) -> &[TextProblem] {
        self.shaped.problems()
    }

    pub(crate) fn measure(&mut self, limit: WidthLimit) -> Result<ContentSize, TextError> {
        let max_width = match limit {
            WidthLimit::Exact(width) => width,
            WidthLimit::Narrowest => self.shaped.min_width(),
            WidthLimit::Unlimited => f32::INFINITY,
        };
        let lines = self.lines(max_width)?;
        Ok(ContentSize {
            width: lines.iter().map(|line| line.width).fold(0.0, f32::max),
            height: lines.iter().map(Line::height).sum(),
            first_baseline: lines.first().map(|line| line.above),
        })
    }

    #[allow(clippy::float_cmp)]
    fn lines(&mut self, max_width: f32) -> Result<&[Line], TextError> {
        let is_known = self
            .measured
            .as_ref()
            .is_some_and(|measured| measured.max_width == max_width);
        if !is_known {
            self.measured = Some(Measured {
                max_width,
                lines: self.shaped.lines(max_width)?,
            });
        }
        Ok(self
            .measured
            .as_ref()
            .map_or(&[], |measured| &measured.lines))
    }

    pub(crate) fn take_lines(&mut self, width: f32) -> Result<Vec<Line>, TextError> {
        self.lines(width)?;
        Ok(self
            .measured
            .take()
            .map_or(Vec::new(), |measured| measured.lines))
    }

    /// Paints lines that belong to the same page.
    pub(crate) fn paint(&self, lines: Vec<PlacedLine>, width: f32) -> PaintedText {
        let mut runs = Vec::new();
        let mut decorations = Vec::new();
        for PlacedLine { mut line, x, top } in lines {
            let x = x + self.align_line(&mut line, width);
            let baseline = top + line.above;
            decorations.extend(self.decorations(&line, x, baseline));
            runs.extend(
                line.runs
                    .into_iter()
                    .map(|run| self.painted_run(run, x, baseline)),
            );
        }
        PaintedText {
            tag: self.tag,
            text: self.shaped.text().into(),
            runs,
            decorations,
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
                line.justify(self.shaped.text(), width);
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
            x: x + run.x,
            baseline,
            range: run.range,
            glyphs: run.glyphs,
        }
    }

    /// Underlines and strikethroughs of one line. Their position comes from the
    /// font that was asked for, so they stay level when another font fills in.
    fn decorations(&self, line: &Line, x: f32, baseline: f32) -> Vec<PaintedLine> {
        let mut painted = Vec::new();
        for (span, extent) in span_extents(line) {
            let paint = self.spans[span];
            let Some(face) = self
                .shaped
                .span_font(span)
                .and_then(|font| self.fonts.face(font))
            else {
                continue;
            };
            let metrics = face.metrics();
            let mut draw = |decoration: Decoration| {
                painted.push(PaintedLine {
                    rect: Rect {
                        x: x + extent.start,
                        y: baseline - decoration.offset * paint.size,
                        width: extent.end - extent.start,
                        height: decoration.thickness * paint.size,
                    },
                    color: paint.color,
                });
            };
            if paint.underline {
                draw(metrics.underline);
            }
            if paint.strikethrough {
                draw(metrics.strikethrough);
            }
        }
        painted
    }
}

/// The left and right edge of each span on a line, joined where its runs touch.
fn span_extents(line: &Line) -> Vec<(usize, Range<f32>)> {
    const TOUCHING: f32 = 0.01;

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

fn size_of(style: &TextStyle) -> Length {
    style.size.unwrap_or(DEFAULT_SIZE)
}

fn resolve_text(
    content: &SpanContent,
    numbers: Option<PageNumbers>,
) -> Result<Cow<'_, str>, LayoutError> {
    let numbers = || numbers.ok_or(LayoutError::PageNumberInContent);
    Ok(match content {
        SpanContent::Text(text) => Cow::Borrowed(text),
        SpanContent::PageNumber => Cow::Owned(numbers()?.current.to_string()),
        SpanContent::PageCount => Cow::Owned(numbers()?.count.to_string()),
    })
}

fn text_span<'a>(text: &'a str, style: &'a TextStyle) -> TextSpan<'a> {
    TextSpan {
        text,
        family: style.family.as_deref(),
        style: FontStyle::new(style.bold.unwrap_or(false), style.italic.unwrap_or(false)),
        size: size_of(style).points(),
    }
}

fn span_paint(style: &TextStyle) -> SpanPaint {
    SpanPaint {
        color: style.color.unwrap_or(Color::BLACK),
        size: size_of(style).points(),
        underline: style.underline.unwrap_or(false),
        strikethrough: style.strikethrough.unwrap_or(false),
    }
}
