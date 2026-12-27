use crate::{FontFace, FontFamily, FontStyle, TextError};

/// The fonts a document can use.
///
/// The first family is the default. Characters that a family lacks are taken
/// from the other families in the order they were added. Emoji come from the font
/// that is added with [`Fonts::emoji`].
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct Fonts {
    families: Vec<FontFamily>,
    /// The place of the emoji font in `families`.
    emoji: Option<usize>,
}

/// Identifies a font within [`Fonts`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontId {
    family: usize,
    bold: bool,
    italic: bool,
}

impl FontId {
    fn new(family: usize, style: FontStyle) -> Self {
        Self {
            family,
            bold: style.bold,
            italic: style.italic,
        }
    }

    pub(crate) fn style(self) -> FontStyle {
        FontStyle::new(self.bold, self.italic)
    }
}

impl Fonts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn family(mut self, family: FontFamily) -> Self {
        self.families.push(family);
        self
    }

    /// Adds the font for emoji. It is used for other characters only if no other font has them.
    pub fn emoji(mut self, family: FontFamily) -> Self {
        self.emoji = Some(self.families.len());
        self.families.push(family);
        self
    }

    pub fn families(&self) -> &[FontFamily] {
        &self.families
    }

    /// Finds the font for a family and style. Without a name, the default family is used.
    pub fn select(&self, family: Option<&str>, style: FontStyle) -> Result<FontId, TextError> {
        let index = match family {
            Some(name) => self
                .families
                .iter()
                .position(|family| family.name() == name)
                .ok_or_else(|| TextError::UnknownFamily(name.to_owned()))?,
            None => usize::from(self.emoji == Some(0)),
        };
        let family = self.families.get(index).ok_or(TextError::NoFonts)?;
        match family.face(style) {
            Some(_) => Ok(FontId::new(index, style)),
            None => Err(TextError::MissingStyle {
                family: family.name().to_owned(),
                style,
            }),
        }
    }

    pub(crate) fn family_name(&self, id: FontId) -> Option<&str> {
        self.families.get(id.family).map(FontFamily::name)
    }

    pub(crate) fn faces_with_style(
        &self,
        style: FontStyle,
    ) -> impl Iterator<Item = (FontId, &FontFace)> {
        self.families
            .iter()
            .enumerate()
            .filter(|&(index, _)| Some(index) != self.emoji)
            .filter_map(move |(index, family)| {
                Some((FontId::new(index, style), family.face(style)?))
            })
    }

    /// The font for emoji, which has only one style.
    pub(crate) fn emoji_face(&self) -> Option<(FontId, &FontFace)> {
        let index = self.emoji?;
        let face = self.families.get(index)?.face(FontStyle::REGULAR)?;
        Some((FontId::new(index, FontStyle::REGULAR), face))
    }

    /// Returns nothing when the id came from other [`Fonts`].
    pub fn face(&self, id: FontId) -> Option<&FontFace> {
        self.families.get(id.family)?.face(id.style())
    }
}
