use std::ops::Range;

use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use unicode_bidi::{BidiInfo, Level};

use crate::itemize::{Item, StyledRange};
use crate::paragraph::{Cut, ParagraphInput, ShapedItem, ShapedParagraph, Source};
use crate::shape::Shaper;
use crate::unicode::{is_word_space, normalize};
use crate::{FontId, FontStyle, Fonts, Glyph, TextError, TextProblem};

/// A piece of text with one style.
#[derive(Clone, Copy, Debug)]
pub struct TextSpan<'a> {
    pub text: &'a str,
    /// Without a name, the default family is used.
    pub family: Option<&'a str>,
    pub style: FontStyle,
    pub size: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextOptions<'a> {
    /// A language tag. Some fonts draw characters differently depending on it.
    pub language: Option<&'a str>,
    /// Line height as a multiple of the font size. Without it, the font decides.
    pub line_height: Option<f32>,
    /// Whether every line reads from right to left. Otherwise the first letter decides.
    pub is_right_to_left: bool,
}

/// The space that text needs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSize {
    pub width: f32,
    pub height: f32,
    /// Distance from the top down to the baseline of the first line.
    pub first_baseline: Option<f32>,
}

/// Text that is shaped once and can then be cut into lines of any width.
pub struct ShapedText<'a> {
    fonts: &'a Fonts,
    options: TextOptions<'a>,
    text: String,
    span_fonts: Vec<FontId>,
    paragraphs: Vec<ShapedParagraph>,
    problems: Vec<TextProblem>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Ordered as in the text. Each run has its own position.
    pub runs: Vec<LineRun>,
    /// Width without trailing spaces.
    pub width: f32,
    /// Distance from the top of the line down to the baseline.
    pub above: f32,
    /// Distance from the baseline down to the bottom of the line.
    pub below: f32,
    pub is_right_to_left: bool,
    /// Whether the next line starts because of a forced break or the end of the text.
    pub ends_paragraph: bool,
}

/// Glyphs next to each other that share a font, size and span.
#[derive(Clone, Debug, PartialEq)]
pub struct LineRun {
    /// Byte offsets into [`ShapedText::text`].
    pub range: Range<usize>,
    pub span: usize,
    pub font: FontId,
    pub size: f32,
    /// Distance from the left edge of the line.
    pub x: f32,
    /// Ordered from left to right.
    pub glyphs: Vec<Glyph>,
    /// Spaces at the end of a line, which do not count toward its width.
    pub is_trailing_space: bool,
}

/// How far a line reaches from its baseline.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Extent {
    above: f32,
    below: f32,
}

impl Extent {
    fn new(fonts: &Fonts, font: FontId, size: f32, line_height: Option<f32>) -> Self {
        let Some(face) = fonts.face(font) else {
            return Self::default();
        };
        let metrics = face.metrics();
        let ascent = metrics.ascent * size;
        let descent = metrics.descent * size;
        let height = match line_height {
            Some(factor) => factor * size,
            None => ascent + descent + metrics.line_gap * size,
        };
        let spacing = (height - ascent - descent) / 2.0;
        Self {
            above: ascent + spacing,
            below: descent + spacing,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            above: self.above.max(other.above),
            below: self.below.max(other.below),
        }
    }
}

impl<'a> ShapedText<'a> {
    pub fn new(
        spans: &[TextSpan<'_>],
        fonts: &'a Fonts,
        options: TextOptions<'a>,
    ) -> Result<Self, TextError> {
        let (text, styles) = join_spans(spans, fonts)?;
        let bidi = BidiInfo::new(&text, options.is_right_to_left.then(Level::rtl));
        let segmenter = LineSegmenter::new_auto(LineBreakOptions::default());
        let mut shaper = Shaper::new(options.language);
        let mut problems = Vec::new();

        let mut paragraphs = bidi
            .paragraphs
            .iter()
            .map(|paragraph| {
                let range = without_line_break(&text, paragraph.range.clone());
                let input = ParagraphInput {
                    text: &text,
                    styles: clip(&styles, &range),
                    levels: &bidi.levels,
                    direction: paragraph.level,
                    empty_extent: extent_at(&styles, range.start, fonts, options.line_height),
                    range,
                };
                ShapedParagraph::new(input, fonts, &mut shaper, segmenter, &mut problems)
            })
            .collect::<Result<Vec<_>, _>>()?;
        paragraphs.shrink_to_fit();
        let mut span_fonts = spans
            .iter()
            .map(|span| fonts.select(span.family, span.style))
            .collect::<Result<Vec<_>, _>>()?;
        span_fonts.shrink_to_fit();

        Ok(Self {
            fonts,
            options,
            text,
            span_fonts,
            paragraphs,
            problems,
        })
    }

    /// The text of all spans with line breaks and control characters cleaned up.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn problems(&self) -> &[TextProblem] {
        &self.problems
    }

    /// The font that was asked for, which can differ from the one used for a character.
    pub fn span_font(&self, span: usize) -> Option<FontId> {
        self.span_fonts.get(span).copied()
    }

    fn source(&self) -> Source<'_> {
        Source {
            text: &self.text,
            fonts: self.fonts,
        }
    }

    /// The narrowest width that keeps every word whole.
    #[allow(clippy::cast_possible_truncation)]
    pub fn min_width(&self) -> f32 {
        self.paragraphs
            .iter()
            .map(|paragraph| paragraph.min_width(self.source()))
            .fold(0.0, f64::max) as f32
    }

    /// Finds out how much space the text needs without building its lines.
    #[allow(clippy::cast_possible_truncation)]
    pub fn measure(&self, max_width: f32) -> TextSize {
        let mut size = TextSize::default();
        for paragraph in &self.paragraphs {
            for cut in paragraph.cut_lines(self.source(), f64::from(max_width)) {
                let extent = self.extent_of(paragraph, cut);
                size.width = size
                    .width
                    .max(paragraph.width_of(cut, self.source()) as f32);
                size.height += extent.above + extent.below;
                size.first_baseline = size.first_baseline.or(Some(extent.above));
            }
        }
        size
    }

    /// Cuts the text into lines. Words that are wider than a line are split.
    pub fn lines(&self, max_width: f32) -> Result<Vec<Line>, TextError> {
        let mut shaper = Shaper::new(self.options.language);
        let mut lines = Vec::new();
        for paragraph in &self.paragraphs {
            let cuts = paragraph.cut_lines(self.source(), f64::from(max_width));
            lines.reserve_exact(cuts.len());
            for cut in cuts {
                lines.push(self.build_line(paragraph, cut, &mut shaper)?);
            }
        }
        Ok(lines)
    }

    fn extent_of(&self, paragraph: &ShapedParagraph, cut: Cut) -> Extent {
        paragraph
            .items
            .iter()
            .map(|shaped| &shaped.item)
            .filter(|item| overlap(&item.range, cut.start, cut.end).is_some())
            .map(|item| Extent::new(self.fonts, item.font, item.size, self.options.line_height))
            .reduce(Extent::union)
            .unwrap_or(paragraph.empty_extent)
    }

    fn build_line(
        &self,
        paragraph: &ShapedParagraph,
        cut: Cut,
        shaper: &mut Shaper,
    ) -> Result<Line, TextError> {
        let mut runs = Vec::new();
        let mut levels = Vec::new();
        let hyphen = paragraph.hyphen_at(cut.visible_end, self.source());
        for shaped in &paragraph.items {
            let Some(range) = overlap(&shaped.item.range, cut.start, cut.end) else {
                continue;
            };
            let mut glyphs = self.glyphs_for(shaped, range.clone(), shaper)?;
            let item = &shaped.item;
            if let Some(hyphen) = hyphen.filter(|hyphen| range.contains(&hyphen.text_start())) {
                // Glyphs are ordered from left to right in both directions.
                let end = if item.level.is_rtl() { 0 } else { glyphs.len() };
                glyphs.insert(end, hyphen);
            }
            let (visible, trailing) = split_trailing(range, glyphs, cut.visible_end);
            for (part, level, is_trailing_space) in [
                (visible, item.level, false),
                (trailing, paragraph.direction, true),
            ] {
                if let Some((range, glyphs)) = part {
                    runs.push(line_run(item, range, glyphs, is_trailing_space));
                    levels.push(level);
                }
            }
        }
        runs.shrink_to_fit();

        let width = position_runs(&mut runs, &levels);
        let extent = self.extent_of(paragraph, cut);
        Ok(Line {
            runs,
            width,
            above: extent.above,
            below: extent.below,
            is_right_to_left: paragraph.direction.is_rtl(),
            ends_paragraph: cut.end == paragraph.range.end,
        })
    }

    /// Takes the glyphs of `range` from an item, shaping again if the cut changes how they look.
    fn glyphs_for(
        &self,
        source: &ShapedItem,
        range: Range<usize>,
        shaper: &mut Shaper,
    ) -> Result<Vec<Glyph>, TextError> {
        let is_whole = range == source.item.range;
        let cut_changes_shape = source.glyphs.iter().any(|glyph| {
            glyph.depends_on_previous
                && (glyph.text_start() == range.start || glyph.text_start() == range.end)
        });
        if !is_whole && cut_changes_shape {
            return shaper.shape(&self.text, range, &source.item, self.fonts);
        }
        if is_whole {
            return Ok(source.glyphs.clone());
        }
        let is_in_range = |glyph: &&Glyph| range.contains(&glyph.text_start());
        let mut glyphs = Vec::with_capacity(source.glyphs.iter().filter(is_in_range).count());
        glyphs.extend(source.glyphs.iter().filter(is_in_range));
        Ok(glyphs)
    }
}

impl Line {
    pub fn height(&self) -> f32 {
        self.above + self.below
    }

    /// Widens the spaces between words until the line is `width` wide.
    ///
    /// Lines without spaces stay as they are.
    #[allow(clippy::cast_precision_loss)]
    pub fn justify(&mut self, text: &str, width: f32) {
        let is_space = |glyph: &Glyph| {
            text[glyph.text_start()..]
                .chars()
                .next()
                .is_some_and(is_word_space)
        };
        let visible = || self.runs.iter().filter(|run| !run.is_trailing_space);
        let spaces = visible()
            .flat_map(|run| &run.glyphs)
            .filter(|glyph| is_space(glyph))
            .count();
        let missing = width - self.width;
        if spaces == 0 || missing <= 0.0 {
            return;
        }

        let extra = missing / spaces as f32;
        let mut order: Vec<usize> = (0..self.runs.len()).collect();
        order.sort_by(|&a, &b| self.runs[a].x.total_cmp(&self.runs[b].x));

        let mut shift = 0.0;
        for index in order {
            let run = &mut self.runs[index];
            run.x += shift;
            if run.is_trailing_space {
                continue;
            }
            for glyph in run.glyphs.iter_mut().filter(|glyph| is_space(glyph)) {
                glyph.advance += extra;
                shift += extra;
            }
        }
        self.width = width;
    }
}

impl LineRun {
    pub fn width(&self) -> f32 {
        self.glyphs.iter().map(|glyph| glyph.advance).sum()
    }
}

fn join_spans(
    spans: &[TextSpan<'_>],
    fonts: &Fonts,
) -> Result<(String, Vec<StyledRange>), TextError> {
    let mut text = String::new();
    let mut styles = Vec::with_capacity(spans.len());
    for (index, span) in spans.iter().enumerate() {
        let start = text.len();
        text.push_str(&normalize(span.text));
        styles.push(StyledRange {
            range: start..text.len(),
            span: index,
            font: fonts.select(span.family, span.style)?,
            size: span.size,
        });
    }
    Ok((text, styles))
}

fn without_line_break(text: &str, range: Range<usize>) -> Range<usize> {
    let length = text[range.clone()].trim_end_matches('\n').len();
    range.start..range.start + length
}

fn overlap(range: &Range<usize>, start: usize, end: usize) -> Option<Range<usize>> {
    let shared = range.start.max(start)..range.end.max(end);
    (!shared.is_empty()).then_some(shared)
}

fn clip(styles: &[StyledRange], range: &Range<usize>) -> Vec<StyledRange> {
    styles
        .iter()
        .filter_map(|style| {
            Some(StyledRange {
                range: overlap(&style.range, range.start, range.end)?,
                ..style.clone()
            })
        })
        .collect()
}

fn extent_at(
    styles: &[StyledRange],
    offset: usize,
    fonts: &Fonts,
    line_height: Option<f32>,
) -> Extent {
    styles
        .iter()
        .find(|style| style.range.contains(&offset))
        .map(|style| Extent::new(fonts, style.font, style.size, line_height))
        .unwrap_or_default()
}

type RunPart = Option<(Range<usize>, Vec<Glyph>)>;

fn split_trailing(
    range: Range<usize>,
    glyphs: Vec<Glyph>,
    visible_end: usize,
) -> (RunPart, RunPart) {
    if range.end <= visible_end {
        return (Some((range, glyphs)), None);
    }
    if range.start >= visible_end {
        return (None, Some((range, glyphs)));
    }
    let (mut visible, mut trailing): (Vec<Glyph>, Vec<Glyph>) = glyphs
        .into_iter()
        .partition(|glyph| glyph.text_start() < visible_end);
    visible.shrink_to_fit();
    trailing.shrink_to_fit();
    (
        Some((range.start..visible_end, visible)),
        Some((visible_end..range.end, trailing)),
    )
}

fn line_run(
    item: &Item,
    range: Range<usize>,
    glyphs: Vec<Glyph>,
    is_trailing_space: bool,
) -> LineRun {
    LineRun {
        range,
        span: item.span,
        font: item.font,
        size: item.size,
        x: 0.0,
        glyphs,
        is_trailing_space,
    }
}

/// Places runs in reading direction and returns the width of the visible ones.
fn position_runs(runs: &mut [LineRun], levels: &[Level]) -> f32 {
    let visual_order = BidiInfo::reorder_visual(levels);
    // Trailing spaces hang over the left edge when the line reads from right to left.
    let hanging: f32 = visual_order
        .iter()
        .map(|&index| &runs[index])
        .take_while(|run| run.is_trailing_space)
        .map(LineRun::width)
        .sum();
    let mut x = -hanging;
    let mut visible_width = 0.0;
    for index in visual_order {
        let run = &mut runs[index];
        run.x = x;
        let width = run.width();
        x += width;
        if !run.is_trailing_space {
            visible_width += width;
        }
    }
    visible_width
}

#[cfg(kani)]
mod proofs {
    use super::overlap;

    #[kani::proof]
    fn an_overlap_is_in_both_ranges() {
        let (start, end): (usize, usize) = kani::any();
        let (other_start, other_end): (usize, usize) = kani::any();
        let place: usize = kani::any();
        let is_in_both = (start..end).contains(&place) && (other_start..other_end).contains(&place);
        let is_shared = overlap(&(start..end), other_start, other_end)
            .is_some_and(|shared| shared.contains(&place));
        assert_eq!(is_shared, is_in_both);
    }
}
