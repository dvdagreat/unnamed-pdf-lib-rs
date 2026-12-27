//! Writes one run of glyphs so that it looks right and can be read as text.

use std::ops::Range;

use layout::PaintedRun;
use pdf_writer::{Content, Name, Str, TextStr};
use text::Glyph;

use crate::font::{UNITS_PER_SIZE, UsedFont};
use crate::marks::PlacedMark;

const SPAN: Name = Name(b"Span");

/// Position errors below this many points are not visible.
const TOLERANCE: f32 = 0.005;

/// Glyphs that together stand for a piece of text, such as a ligature or a syllable.
struct Cluster<'a> {
    text: &'a str,
    glyphs: &'a [Glyph],
    /// Whether the text reads from right to left.
    is_reversed: bool,
}

impl<'a> Cluster<'a> {
    /// Splits the text over the glyphs that take up width, one character each.
    /// The last one gets what is left. Other glyphs are marks and get nothing.
    fn glyph_texts(&self) -> Vec<Option<&'a str>> {
        let mut wide: Vec<usize> = (0..self.glyphs.len())
            .filter(|&index| self.glyphs[index].advance > TOLERANCE)
            .collect();
        if self.is_reversed {
            wide.reverse();
        }

        let mut texts = vec![None; self.glyphs.len()];
        let mut rest = self.text;
        let last = wide.pop().unwrap_or(0);
        for index in wide {
            let end = rest.chars().next().map_or(0, char::len_utf8);
            let (character, remaining) = rest.split_at(end);
            texts[index] = Some(character);
            rest = remaining;
        }
        texts[last] = Some(rest);
        texts
    }
}

/// A glyph that stands for text.
pub(crate) struct PlacedGlyph<'a> {
    pub(crate) glyph: u16,
    pub(crate) text: &'a str,
    pub(crate) x: f32,
    /// Distance above the baseline.
    pub(crate) rise: f32,
}

/// Lists the glyphs of a run with their places. Leaves out those that stand for no text.
pub(crate) fn placed_glyphs<'a>(run: &'a PaintedRun, text: &'a str) -> Vec<PlacedGlyph<'a>> {
    let mut pen = run.x;
    let mut placed = Vec::with_capacity(run.glyphs.len());
    for cluster in clusters(run, text) {
        for (glyph, text) in cluster.glyphs.iter().zip(cluster.glyph_texts()) {
            if let Some(text) = text {
                placed.push(PlacedGlyph {
                    glyph: glyph.id,
                    text,
                    x: pen + glyph.x_offset,
                    rise: glyph.y_offset,
                });
            }
            pen += glyph.advance;
        }
    }
    placed
}

/// Shows a run and returns the marks that have to be drawn on top of it.
pub(crate) fn show_run(
    content: &mut Content,
    font: &mut UsedFont<'_>,
    run: &PaintedRun,
    text: &str,
    baseline: f32,
) -> Vec<PlacedMark> {
    let mut writer = RunWriter {
        content,
        size: run.size,
        baseline,
        pen: run.x,
        drawn_to: run.x,
        rise: 0.0,
        pending: Vec::new(),
        marks: Vec::new(),
    };
    writer
        .content
        .set_text_matrix([1.0, 0.0, 0.0, 1.0, run.x, baseline]);
    for cluster in clusters(run, text) {
        writer.show_cluster(font, &cluster);
    }
    writer.flush();
    writer.set_rise(0.0);
    writer.marks
}

struct RunWriter<'a> {
    content: &'a mut Content,
    size: f32,
    baseline: f32,
    /// Where the next glyph belongs.
    pen: f32,
    /// Where the viewer would draw the next glyph.
    drawn_to: f32,
    rise: f32,
    pending: Vec<Piece>,
    marks: Vec<PlacedMark>,
}

enum Piece {
    Glyphs(Vec<u8>),
    Adjustment(f32),
}

impl RunWriter<'_> {
    fn show_cluster(&mut self, font: &mut UsedFont<'_>, cluster: &Cluster<'_>) {
        for (glyph, text) in cluster.glyphs.iter().zip(cluster.glyph_texts()) {
            let Some(text) = text else {
                self.place_mark(glyph);
                continue;
            };
            match font.code_for(glyph.id, text) {
                Some(code) => self.show_glyph(font, glyph, code),
                None => self.show_replaced(font, glyph, text),
            }
        }
    }

    fn place_mark(&mut self, glyph: &Glyph) {
        self.marks.push(PlacedMark {
            glyph: glyph.id,
            x: self.pen + glyph.x_offset,
            y: self.baseline + glyph.y_offset,
        });
        self.pen += glyph.advance;
    }

    /// Shows a glyph whose code stands for other text, with the right text beside it.
    fn show_replaced(&mut self, font: &mut UsedFont<'_>, glyph: &Glyph, text: &str) {
        let Some(code) = font.any_code(glyph.id, text) else {
            return;
        };
        self.flush();
        self.content
            .begin_marked_content_with_properties(SPAN)
            .properties()
            .actual_text(TextStr(text));
        self.show_glyph(font, glyph, code);
        self.flush();
        self.content.end_marked_content();
    }

    fn show_glyph(&mut self, font: &UsedFont<'_>, glyph: &Glyph, code: u16) {
        self.set_rise(glyph.y_offset);
        self.move_to(self.pen + glyph.x_offset);
        self.push(code);
        self.drawn_to += font.advance(glyph.id) * self.size;
        self.pen += glyph.advance;
    }

    fn push(&mut self, code: u16) {
        let bytes = code.to_be_bytes();
        match self.pending.last_mut() {
            Some(Piece::Glyphs(shown)) => shown.extend(bytes),
            _ => self.pending.push(Piece::Glyphs(bytes.to_vec())),
        }
    }

    fn move_to(&mut self, x: f32) {
        let distance = x - self.drawn_to;
        if distance.abs() > TOLERANCE {
            self.pending
                .push(Piece::Adjustment(-distance / self.size * UNITS_PER_SIZE));
            self.drawn_to = x;
        }
    }

    fn set_rise(&mut self, rise: f32) {
        if (rise - self.rise).abs() > TOLERANCE {
            self.flush();
            self.content.set_rise(rise);
            self.rise = rise;
        }
    }

    fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        if let [Piece::Glyphs(glyphs)] = self.pending.as_slice() {
            self.content.show(Str(glyphs));
        } else {
            let mut show = self.content.show_positioned();
            let mut items = show.items();
            for piece in &self.pending {
                match piece {
                    Piece::Glyphs(glyphs) => items.show(Str(glyphs)),
                    Piece::Adjustment(amount) => items.adjust(*amount),
                };
            }
        }
        self.pending.clear();
    }
}

fn clusters<'a>(run: &'a PaintedRun, text: &'a str) -> impl Iterator<Item = Cluster<'a>> {
    let mut starts: Vec<usize> = run.glyphs.iter().map(Glyph::text_start).collect();
    let is_reversed = starts.first() > starts.last();
    starts.sort_unstable();
    starts.dedup();

    run.glyphs
        .chunk_by(|left, right| left.cluster == right.cluster)
        .map(move |glyphs| Cluster {
            text: &text[cluster_range(&starts, glyphs[0].text_start(), run.range.end)],
            glyphs,
            is_reversed,
        })
}

/// A cluster reaches up to the start of the next one.
fn cluster_range(starts: &[usize], start: usize, run_end: usize) -> Range<usize> {
    let next = starts.partition_point(|&other| other <= start);
    start..starts.get(next).copied().unwrap_or(run_end)
}
