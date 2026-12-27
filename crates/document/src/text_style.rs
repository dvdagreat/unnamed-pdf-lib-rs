use crate::{Color, Length};

/// How text looks. Values that are not set come from the surrounding component.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub family: Option<String>,
    pub size: Option<Length>,
    pub color: Option<Color>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strikethrough: Option<bool>,
}

impl TextStyle {
    /// Fills in values that are not set from `parent`.
    #[must_use]
    pub fn or(self, parent: &Self) -> Self {
        Self {
            family: self.family.or_else(|| parent.family.clone()),
            size: self.size.or(parent.size),
            color: self.color.or(parent.color),
            bold: self.bold.or(parent.bold),
            italic: self.italic.or(parent.italic),
            underline: self.underline.or(parent.underline),
            strikethrough: self.strikethrough.or(parent.strikethrough),
        }
    }
}

/// Adds the methods that set text styles. `$style` is the path to the [`TextStyle`].
macro_rules! text_style_methods {
    ($($style:ident).+) => {
        /// Uses the font family that was registered with this name.
        pub fn family(mut self, name: impl Into<String>) -> Self {
            self.$($style).+.family = Some(name.into());
            self
        }

        pub fn size(mut self, size: $crate::Length) -> Self {
            self.$($style).+.size = Some(size);
            self
        }

        pub fn color(mut self, color: $crate::Color) -> Self {
            self.$($style).+.color = Some(color);
            self
        }

        /// The font family must have a bold font.
        pub fn bold(mut self, enabled: bool) -> Self {
            self.$($style).+.bold = Some(enabled);
            self
        }

        /// The font family must have an italic font.
        pub fn italic(mut self, enabled: bool) -> Self {
            self.$($style).+.italic = Some(enabled);
            self
        }

        pub fn underline(mut self, enabled: bool) -> Self {
            self.$($style).+.underline = Some(enabled);
            self
        }

        pub fn strikethrough(mut self, enabled: bool) -> Self {
            self.$($style).+.strikethrough = Some(enabled);
            self
        }
    };
}
pub(crate) use text_style_methods;
