//! Splits text into pieces that can be shaped with one font, script and direction.

use std::ops::Range;

use harfrust::font::charmap::Charmap;
use harfrust::{Script, unicode};
use icu_segmenter::GraphemeClusterSegmenter;
use unicode_bidi::Level;

use crate::unicode::is_invisible;
use crate::{FontFace, FontFamily, FontId, FontStyle, Fonts, TextError};

/// Text with the same style, as byte offsets into the whole text.
#[derive(Clone, Debug)]
pub(crate) struct StyledRange {
    pub(crate) range: Range<usize>,
    pub(crate) span: usize,
    pub(crate) font: FontId,
    pub(crate) size: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) range: Range<usize>,
    pub(crate) span: usize,
    pub(crate) font: FontId,
    pub(crate) size: f32,
    pub(crate) level: Level,
    pub(crate) script: Script,
}

/// `levels` has one entry for each byte of `text`.
pub(crate) fn itemize(
    text: &str,
    styles: &[StyledRange],
    levels: &[Level],
    fonts: &Fonts,
) -> Result<Vec<Item>, TextError> {
    let scripts = resolve_scripts(text);
    let mut items: Vec<Item> = Vec::new();

    for style in styles {
        let mut chooser = FontChooser::new(fonts, style.font);
        for cluster in graphemes(&text[style.range.clone()], style.range.start) {
            let item = Item {
                font: chooser.choose(&text[cluster.clone()])?,
                level: levels[cluster.start],
                script: scripts[cluster.start],
                span: style.span,
                size: style.size,
                range: cluster,
            };
            match items.last_mut().filter(|last| can_join(last, &item)) {
                Some(last) => last.range.end = item.range.end,
                None => items.push(item),
            }
        }
    }
    Ok(items)
}

fn can_join(left: &Item, right: &Item) -> bool {
    left.span == right.span
        && left.font == right.font
        && left.level == right.level
        && left.script == right.script
}

fn graphemes(text: &str, offset: usize) -> impl Iterator<Item = Range<usize>> {
    let mut boundaries = GraphemeClusterSegmenter::new().segment_str(text);
    let mut start = boundaries.next();
    std::iter::from_fn(move || {
        let end = boundaries.next()?;
        let range = start? + offset..end + offset;
        start = Some(end);
        Some(range)
    })
}

/// Finds the script of each byte. Shared characters such as spaces and digits
/// take the script of the text before them, or after them at the start.
fn resolve_scripts(text: &str) -> Vec<Script> {
    let is_shared = |script: Script| {
        script == Script::COMMON || script == Script::INHERITED || script == Script::UNKNOWN
    };
    let script_of = |character: char| unicode::script(u32::from(character));
    let mut current = text
        .chars()
        .map(script_of)
        .find(|&script| !is_shared(script))
        .unwrap_or(Script::COMMON);

    let mut scripts = Vec::with_capacity(text.len());
    for character in text.chars() {
        let script = script_of(character);
        if !is_shared(script) {
            current = script;
        }
        scripts.resize(scripts.len() + character.len_utf8(), current);
    }
    scripts
}

/// Picks the first font that has every character of a cluster.
struct FontChooser<'a> {
    fonts: &'a Fonts,
    style: FontStyle,
    candidates: Vec<Candidate<'a>>,
    last_used: usize,
}

struct Candidate<'a> {
    id: FontId,
    charmap: Charmap<'a>,
}

impl<'a> FontChooser<'a> {
    fn new(fonts: &'a Fonts, preferred: FontId) -> Self {
        let mut candidates: Vec<Candidate> = fonts
            .faces_with_style(preferred.style())
            .map(|(id, face)| Candidate {
                id,
                charmap: face.charmap(),
            })
            .collect();
        candidates.sort_by_key(|candidate| candidate.id != preferred);
        Self {
            fonts,
            style: preferred.style(),
            candidates,
            last_used: 0,
        }
    }

    fn choose(&mut self, cluster: &str) -> Result<FontId, TextError> {
        let covers = |candidate: &Candidate| covers(candidate.charmap, cluster);
        let stays = cluster.chars().all(char::is_whitespace)
            && self.candidates.get(self.last_used).is_some_and(covers);
        if !stays {
            self.last_used = self
                .candidates
                .iter()
                .position(covers)
                .ok_or_else(|| self.explain_missing(cluster))?;
        }
        Ok(self.candidates[self.last_used].id)
    }

    /// Tells apart a missing character and a missing bold or italic font.
    fn explain_missing(&self, cluster: &str) -> TextError {
        let has_cluster = |family: &&FontFamily| {
            FontStyle::ALL
                .iter()
                .filter_map(|&style| family.face(style))
                .any(|face: &FontFace| covers(face.charmap(), cluster))
        };
        match self.fonts.families().iter().find(has_cluster) {
            Some(family) => TextError::MissingStyle {
                family: family.name().to_owned(),
                style: self.style,
            },
            None => TextError::MissingCharacter(cluster.to_owned()),
        }
    }
}

fn covers(charmap: Charmap<'_>, cluster: &str) -> bool {
    cluster
        .chars()
        .all(|character| is_invisible(character) || charmap.map_unicode(character).is_some())
}
