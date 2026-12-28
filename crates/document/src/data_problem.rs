use std::fmt;

/// Something that a template needs and its data does not have.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DataProblem {
    #[error("the data has no value for {0}")]
    Missing(DataUse),

    #[error("the data has a list or an object instead of text for {0}")]
    NotText(DataUse),

    #[error("the data has something else than a list for {0}")]
    NotList(DataUse),

    #[error("the data leaves no section to show, so the document has one empty page")]
    NoSections,
}

/// Where a template uses a value of its data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataUse {
    /// The name in the design, such as `customer.name` or `item.price`.
    pub name: String,
    /// Where the data should have the value. If it belongs to a repeated item,
    /// this is the first item with the problem, such as `items.3.price`.
    pub path: String,
    /// How many repeated items have the problem. Zero if the value belongs to none.
    pub items: usize,
    /// All places in the design, such as `sections[0].children[2].text`.
    pub places: Vec<String>,
}

impl fmt::Display for DataUse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "`{}`", self.name)?;
        if self.items > 0 {
            let items = if self.items == 1 { "item" } else { "items" };
            write!(
                formatter,
                " in {} {items}, first at `{}`",
                self.items, self.path
            )?;
        }
        if let [first, others @ ..] = self.places.as_slice() {
            write!(formatter, ", used at `{first}`")?;
            match others.len() {
                0 => {}
                1 => formatter.write_str(" and one other place")?,
                count => write!(formatter, " and {count} other places")?,
            }
        }
        Ok(())
    }
}
