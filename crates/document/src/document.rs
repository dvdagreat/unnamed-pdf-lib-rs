use crate::Section;

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct Document {
    pub sections: Vec<Section>,
}

impl Document {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn section(mut self, section: Section) -> Self {
        self.sections.push(section);
        self
    }
}
