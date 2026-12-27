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

/// Shows where a word can be divided. It is invisible in the middle of a line.
const SOFT_HYPHEN: char = '\u{AD}';
const HYPHENS: [char; 2] = ['\u{2010}', '-'];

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

/// The text with the fonts that it was shaped with.
#[derive(Clone, Copy)]
pub(crate) struct Source<'a> {
    pub(crate) text: &'a str,
    pub(crate) fonts: &'a Fonts,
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
        let mut items = itemize(text, &input.styles, input.levels, fonts, problems)?
            .into_iter()
            .map(|item| {
                let glyphs = shaper.shape(text, item.range.clone(), &item, fonts)?;
                Ok(ShapedItem { item, glyphs })
            })
            .collect::<Result<Vec<_>, TextError>>()?;
        items.shrink_to_fit();

        Ok(Self {
            widths: Widths::new(&items, range.end),
            breaks: find_breaks(text, range.clone(), segmenter),
            range,
            items,
            direction: input.direction,
            empty_extent: input.empty_extent,
        })
    }

    pub(crate) fn width_of(&self, cut: Cut, source: Source<'_>) -> f64 {
        self.widths.between(cut.start, cut.visible_end) + self.hyphen_width(cut.visible_end, source)
    }

    /// The hyphen that a line shows if it ends at `offset`.
    pub(crate) fn hyphen_at(&self, offset: usize, source: Source<'_>) -> Option<Glyph> {
        let text = &source.text[self.range.start..offset];
        if offset == self.range.end || !text.ends_with(SOFT_HYPHEN) {
            return None;
        }
        let before = offset - SOFT_HYPHEN.len_utf8();
        let item = self
            .items
            .iter()
            .map(|shaped| &shaped.item)
            .find(|item| item.range.contains(&before))?;
        let face = source.fonts.face(item.font)?;
        let charmap = face.charmap();
        let id = HYPHENS
            .iter()
            .find_map(|&hyphen| charmap.map_unicode(hyphen))?;
        let id = u16::try_from(id.to_u32()).ok()?;
        Some(Glyph::plain(id, before, face.advance(id) * item.size))
    }

    fn hyphen_width(&self, offset: usize, source: Source<'_>) -> f64 {
        let hyphen = self.hyphen_at(offset, source);
        hyphen.map_or(0.0, |glyph| f64::from(glyph.advance))
    }

    /// The narrowest width that keeps every word whole.
    pub(crate) fn min_width(&self, source: Source<'_>) -> f64 {
        let mut start = self.range.start;
        let mut widest = 0.0_f64;
        for line_break in &self.breaks {
            let cut = Cut {
                start,
                visible_end: line_break.visible_end,
                end: line_break.end,
            };
            widest = widest.max(self.width_of(cut, source));
            start = line_break.end;
        }
        widest
    }

    /// How many of the breaks from `next` can be on a line that starts at `start`.
    fn count_fitting(&self, next: usize, start: usize, limit: f64, source: Source<'_>) -> usize {
        let width = |end: usize| self.widths.between(start, end);
        self.breaks[next..]
            .iter()
            .take_while(|candidate| width(candidate.visible_end) <= limit)
            .enumerate()
            .filter(|(_, candidate)| {
                let end = candidate.visible_end;
                width(end) + self.hyphen_width(end, source) <= limit
            })
            .last()
            .map_or(0, |(position, _)| position + 1)
    }

    /// Fills each line with as many words as fit.
    pub(crate) fn cut_lines(&self, source: Source<'_>, max_width: f64) -> Vec<Cut> {
        let limit = max_width + TOLERANCE;
        let mut cuts = Vec::new();
        let mut start = self.range.start;
        let mut next_break = 0;

        while start < self.range.end {
            let fitting = self.count_fitting(next_break, start, limit, source);
            let cut = if fitting > 0 {
                next_break += fitting;
                let chosen = self.breaks[next_break - 1];
                Cut {
                    start,
                    visible_end: chosen.visible_end,
                    end: chosen.end,
                }
            } else {
                let end = self.split_word(source, start, limit);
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
    fn split_word(&self, source: Source<'_>, start: usize, limit: f64) -> usize {
        let word_end = self
            .breaks
            .iter()
            .map(|candidate| candidate.end)
            .find(|&end| end > start)
            .unwrap_or(self.range.end);
        let boundaries: Vec<usize> = GraphemeClusterSegmenter::new()
            .segment_str(&source.text[start..word_end])
            .skip(1)
            .map(|offset| start + offset)
            .filter(|&offset| self.widths.is_cluster_start(offset))
            .collect();
        let fitting = boundaries
            .iter()
            .take_while(|&&end| {
                self.widths.between(start, end) + self.hyphen_width(end, source) <= limit
            })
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
    let mut breaks: Vec<Break> = segmenter
        .segment_str(&text[range.clone()])
        .skip(1)
        .map(|offset| {
            let end = range.start + offset;
            let visible_end = start + text[start..end].trim_end().len();
            start = end;
            Break { end, visible_end }
        })
        .collect();
    breaks.shrink_to_fit();
    breaks
}

/// Running totals of advances, so that the width of any piece of text is a subtraction.
struct Widths {
    /// The start of each cluster and the width of the text before it.
    clusters: Vec<(u32, f64)>,
    total: f64,
    end: usize,
}

impl Widths {
    fn new(items: &[ShapedItem], end: usize) -> Self {
        let count = items.iter().map(|shaped| shaped.glyphs.len()).sum();
        let mut clusters: Vec<(u32, f64)> = Vec::with_capacity(count);
        clusters.extend(
            items
                .iter()
                .flat_map(|shaped| &shaped.glyphs)
                .map(|glyph| (glyph.cluster, f64::from(glyph.advance))),
        );
        clusters.sort_by_key(|&(start, _)| start);
        clusters.dedup_by(|next, first| {
            let is_same_cluster = next.0 == first.0;
            if is_same_cluster {
                first.1 += next.1;
            }
            is_same_cluster
        });

        let mut total = 0.0;
        for (_, width) in &mut clusters {
            let before = total;
            total += *width;
            *width = before;
        }
        Self {
            clusters,
            total,
            end,
        }
    }

    fn between(&self, start: usize, end: usize) -> f64 {
        self.before(end) - self.before(start)
    }

    fn before(&self, offset: usize) -> f64 {
        let index = self
            .clusters
            .partition_point(|&(start, _)| (start as usize) < offset);
        self.clusters
            .get(index)
            .map_or(self.total, |&(_, before)| before)
    }

    fn is_cluster_start(&self, offset: usize) -> bool {
        offset == self.end
            || self
                .clusters
                .binary_search_by_key(&offset, |&(start, _)| start as usize)
                .is_ok()
    }
}
