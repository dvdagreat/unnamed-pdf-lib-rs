//! Text between two forced line breaks, shaped once and ready to be cut into lines.

use std::ops::Range;

use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenterBorrowed};
use unicode_bidi::Level;

use crate::itemize::{Item, StyledRange, itemize};
use crate::line::Extent;
use crate::shape::Shaper;
use crate::{Fonts, Glyph, TextError, TextProblem};

/// Differences below this are rounding noise when comparing widths.
const TOLERANCE: f64 = 0.01;

pub(crate) struct ShapedParagraph {
    pub(crate) range: Range<usize>,
    pub(crate) items: Vec<ShapedItem>,
    pub(crate) direction: Level,
    /// The height of a line when the paragraph has no glyphs.
    pub(crate) empty_extent: Extent,
    widths: Widths,
    breaks: Vec<Break>,
}

pub(crate) struct ShapedItem {
    pub(crate) item: Item,
    pub(crate) glyphs: Vec<Glyph>,
}

/// A place where a line may end.
#[derive(Clone, Copy)]
struct Break {
    end: usize,
    /// Where the line ends when trailing spaces are ignored.
    visible_end: usize,
}

/// The part of the text that goes on one line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    pub(crate) start: usize,
    pub(crate) visible_end: usize,
    pub(crate) end: usize,
}

pub(crate) struct ParagraphInput<'a> {
    pub(crate) text: &'a str,
    pub(crate) range: Range<usize>,
    pub(crate) styles: Vec<StyledRange>,
    pub(crate) levels: &'a [Level],
    pub(crate) direction: Level,
    pub(crate) empty_extent: Extent,
}

impl ShapedParagraph {
    pub(crate) fn new(
        input: ParagraphInput<'_>,
        fonts: &Fonts,
        shaper: &mut Shaper,
        segmenter: LineSegmenterBorrowed<'_>,
        problems: &mut Vec<TextProblem>,
    ) -> Result<Self, TextError> {
        let ParagraphInput { text, range, .. } = input;
        let items = itemize(text, &input.styles, input.levels, fonts, problems)?
            .into_iter()
            .map(|item| {
                let glyphs = shaper.shape(text, item.range.clone(), &item, fonts)?;
                Ok(ShapedItem { item, glyphs })
            })
            .collect::<Result<Vec<_>, TextError>>()?;

        Ok(Self {
            widths: Widths::new(&items, range.end),
            breaks: find_breaks(text, range.clone(), segmenter),
            range,
            items,
            direction: input.direction,
            empty_extent: input.empty_extent,
        })
    }

    /// The narrowest width that keeps every word whole.
    pub(crate) fn min_width(&self) -> f64 {
        let mut start = self.range.start;
        let mut widest = 0.0_f64;
        for line_break in &self.breaks {
            widest = widest.max(self.widths.between(start, line_break.visible_end));
            start = line_break.end;
        }
        widest
    }

    /// Fills each line with as many words as fit.
    pub(crate) fn cut_lines(&self, text: &str, max_width: f64) -> Vec<Cut> {
        let limit = max_width + TOLERANCE;
        let mut cuts = Vec::new();
        let mut start = self.range.start;
        let mut next_break = 0;

        while start < self.range.end {
            let fitting = self.breaks[next_break..]
                .iter()
                .take_while(|candidate| self.widths.between(start, candidate.visible_end) <= limit)
                .count();
            let cut = if fitting > 0 {
                next_break += fitting;
                let chosen = self.breaks[next_break - 1];
                Cut {
                    start,
                    visible_end: chosen.visible_end,
                    end: chosen.end,
                }
            } else {
                let end = self.split_word(text, start, limit);
                if self
                    .breaks
                    .get(next_break)
                    .is_some_and(|next| next.end == end)
                {
                    next_break += 1;
                }
                Cut {
                    start,
                    visible_end: end,
                    end,
                }
            };
            start = cut.end;
            cuts.push(cut);
        }

        if cuts.is_empty() {
            cuts.push(Cut {
                start,
                visible_end: start,
                end: start,
            });
        }
        cuts
    }

    /// Ends a line inside a word that is wider than the line. Takes at least one character.
    fn split_word(&self, text: &str, start: usize, limit: f64) -> usize {
        let word_end = self
            .breaks
            .iter()
            .map(|candidate| candidate.end)
            .find(|&end| end > start)
            .unwrap_or(self.range.end);
        let boundaries: Vec<usize> = GraphemeClusterSegmenter::new()
            .segment_str(&text[start..word_end])
            .skip(1)
            .map(|offset| start + offset)
            .filter(|&offset| self.widths.is_cluster_start(offset))
            .collect();
        let fitting = boundaries
            .iter()
            .take_while(|&&end| self.widths.between(start, end) <= limit)
            .count();
        boundaries
            .get(fitting.saturating_sub(1))
            .copied()
            .unwrap_or(word_end)
    }
}

fn find_breaks(
    text: &str,
    range: Range<usize>,
    segmenter: LineSegmenterBorrowed<'_>,
) -> Vec<Break> {
    let mut start = range.start;
    segmenter
        .segment_str(&text[range.clone()])
        .skip(1)
        .map(|offset| {
            let end = range.start + offset;
            let visible_end = start + text[start..end].trim_end().len();
            start = end;
            Break { end, visible_end }
        })
        .collect()
}

/// Running totals of advances, so that the width of any piece of text is a subtraction.
struct Widths {
    starts: Vec<usize>,
    totals: Vec<f64>,
    end: usize,
}

impl Widths {
    fn new(items: &[ShapedItem], end: usize) -> Self {
        let mut clusters: Vec<(usize, f64)> = items
            .iter()
            .flat_map(|shaped| &shaped.glyphs)
            .map(|glyph| (glyph.cluster, f64::from(glyph.advance)))
            .collect();
        clusters.sort_by_key(|&(start, _)| start);

        let mut starts = Vec::with_capacity(clusters.len());
        let mut totals = Vec::with_capacity(clusters.len() + 1);
        let mut total = 0.0;
        for (start, advance) in clusters {
            if starts.last() != Some(&start) {
                starts.push(start);
                totals.push(total);
            }
            total += advance;
        }
        totals.push(total);
        Self {
            starts,
            totals,
            end,
        }
    }

    fn between(&self, start: usize, end: usize) -> f64 {
        self.before(end) - self.before(start)
    }

    fn before(&self, offset: usize) -> f64 {
        self.totals[self.starts.partition_point(|&start| start < offset)]
    }

    fn is_cluster_start(&self, offset: usize) -> bool {
        offset == self.end || self.starts.binary_search(&offset).is_ok()
    }
}
