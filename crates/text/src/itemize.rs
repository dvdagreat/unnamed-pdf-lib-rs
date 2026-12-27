//! Splits text into pieces that can be shaped with one font, script and direction.

use std::ops::Range;

use harfrust::font::charmap::Charmap;
use harfrust::{Script, unicode};
use icu_segmenter::GraphemeClusterSegmenter;
use unicode_bidi::Level;

use crate::unicode::{is_emoji, is_invisible};
use crate::{FontId, FontStyle, Fonts, TextError, TextProblem};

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
    /// Shown instead of the text when no font has it.
    pub(crate) replacement: Option<char>,
}

/// `levels` has one entry for each byte of `text`.
pub(crate) fn itemize(
    text: &str,
    styles: &[StyledRange],
    levels: &[Level],
    fonts: &Fonts,
    problems: &mut Vec<TextProblem>,
) -> Result<Vec<Item>, TextError> {
    let scripts = resolve_scripts(text);
    let mut items: Vec<Item> = Vec::new();

    for style in styles {
        let mut chooser = FontChooser::new(fonts, style.font);
        for cluster in graphemes(&text[style.range.clone()], style.range.start) {
            let choice = chooser.choose(&text[cluster.clone()])?;
            if let Some(problem) = choice.problem.filter(|found| !problems.contains(found)) {
                problems.push(problem);
            }
            let item = Item {
                font: choice.font,
                replacement: choice.replacement,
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
    left.replacement.is_none()
        && right.replacement.is_none()
        && left.span == right.span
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

/// Characters that can stand for a missing one, best first.
const REPLACEMENTS: [char; 3] = ['\u{FFFD}', '\u{25A1}', '?'];

/// Picks the first font that has every character of a cluster.
struct FontChooser<'a> {
    fonts: &'a Fonts,
    style: FontStyle,
    candidates: Vec<Candidate<'a>>,
    emoji: Option<Candidate<'a>>,
    last_used: usize,
}

struct Candidate<'a> {
    id: FontId,
    charmap: Charmap<'a>,
}

struct Choice {
    font: FontId,
    replacement: Option<char>,
    problem: Option<TextProblem>,
}

impl From<FontId> for Choice {
    fn from(font: FontId) -> Self {
        Self {
            font,
            replacement: None,
            problem: None,
        }
    }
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
            emoji: fonts.emoji_face().map(|(id, face)| Candidate {
                id,
                charmap: face.charmap(),
            }),
            last_used: 0,
        }
    }

    fn choose(&mut self, cluster: &str) -> Result<Choice, TextError> {
        let covers = |candidate: &Candidate| covers(candidate.charmap, cluster);
        let stays = cluster.chars().all(char::is_whitespace)
            && self.candidates.get(self.last_used).is_some_and(covers);
        if stays {
            return Ok(self.candidates[self.last_used].id.into());
        }
        let emoji = self.emoji.as_ref().filter(|font| covers(font));
        if let Some(font) = emoji.filter(|_| is_emoji(cluster)) {
            return Ok(font.id.into());
        }
        if let Some(index) = self.candidates.iter().position(covers) {
            self.last_used = index;
            return Ok(self.candidates[index].id.into());
        }
        let font = emoji.map(|font| Choice::from(font.id));
        self.in_other_style(cluster)
            .or(font)
            .or_else(|| self.replaced(cluster))
            .ok_or_else(|| TextError::MissingCharacter(cluster.to_owned()))
    }

    fn in_other_style(&self, cluster: &str) -> Option<Choice> {
        let styles = [
            FontStyle::new(self.style.bold, false),
            FontStyle::new(false, self.style.italic),
            FontStyle::REGULAR,
        ];
        let (font, _) = styles
            .into_iter()
            .flat_map(|style| self.fonts.faces_with_style(style))
            .find(|(_, face)| covers(face.charmap(), cluster))?;
        Some(Choice {
            font,
            replacement: None,
            problem: Some(TextProblem::MissingStyle {
                family: self.fonts.family_name(font)?.to_owned(),
                style: self.style,
            }),
        })
    }

    fn replaced(&self, cluster: &str) -> Option<Choice> {
        let (font, replacement) = REPLACEMENTS.into_iter().find_map(|replacement| {
            let has_replacement =
                |candidate: &&Candidate| candidate.charmap.map_unicode(replacement).is_some();
            let candidate = self.candidates.iter().find(has_replacement)?;
            Some((candidate.id, replacement))
        })?;
        Some(Choice {
            font,
            replacement: Some(replacement),
            problem: Some(TextProblem::MissingCharacter(cluster.to_owned())),
        })
    }
}

fn covers(charmap: Charmap<'_>, cluster: &str) -> bool {
    cluster
        .chars()
        .all(|character| is_invisible(character) || charmap.map_unicode(character).is_some())
}
