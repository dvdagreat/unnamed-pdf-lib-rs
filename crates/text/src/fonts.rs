use crate::{FontFace, FontFamily, FontStyle, TextError};

/// The fonts a document can use.
///
/// The first family is the default. Characters that a family lacks are taken
/// from the other families in the order they were added.
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct Fonts {
    families: Vec<FontFamily>,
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
            None => 0,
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
            .filter_map(move |(index, family)| {
                Some((FontId::new(index, style), family.face(style)?))
            })
    }

    /// Returns nothing when the id came from other [`Fonts`].
    pub fn face(&self, id: FontId) -> Option<&FontFace> {
        self.families.get(id.family)?.face(id.style())
    }
}
