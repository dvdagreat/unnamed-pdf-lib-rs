//! Finds values by the names that a design uses.

use std::rc::Rc;

use crate::template::data::Data;
use crate::template::design::Repeat;
use crate::template::pattern::Path;

/// The names that are known in one place of the design.
#[derive(Clone)]
pub(crate) struct Scope<'a> {
    /// Nothing while the design is checked without data.
    data: Option<&'a Data<'a>>,
    item: Option<Rc<Item<'a>>>,
}

/// An item of a list that is being repeated.
pub(crate) struct Item<'a> {
    repeat: &'a Repeat,
    value: &'a Data<'a>,
    index: usize,
    /// Where the list is known.
    around: Scope<'a>,
}

impl<'a> Scope<'a> {
    pub(crate) const fn new(data: &'a Data<'a>) -> Self {
        Self {
            data: Some(data),
            item: None,
        }
    }

    /// Stands for data that has everything.
    pub(crate) const fn sample() -> Self {
        Self {
            data: None,
            item: None,
        }
    }

    pub(crate) const fn is_sample(&self) -> bool {
        self.data.is_none()
    }

    pub(crate) fn inside(&self, repeat: &'a Repeat, index: usize, value: &'a Data<'a>) -> Self {
        Self {
            data: self.data,
            item: Some(Rc::new(Item {
                repeat,
                value,
                index,
                around: self.clone(),
            })),
        }
    }

    pub(crate) fn find(&self, path: &Path) -> Option<&'a Data<'a>> {
        let start = match self.item_of(path) {
            Some(item) => item.value,
            None => self.data?.get(&path.first)?,
        };
        path.rest
            .iter()
            .try_fold(start, |value, name| value.get(name))
    }

    /// The repeated item that a path starts with. Inner names hide outer ones.
    pub(crate) fn item_of(&self, path: &Path) -> Option<&Item<'a>> {
        let item = self.item.as_deref()?;
        if item.repeat.name == path.first {
            Some(item)
        } else {
            item.around.item_of(path)
        }
    }

    /// Where the data should have the value, such as `items.3.name`.
    pub(crate) fn full_path(&self, path: &Path) -> String {
        let Some(item) = self.item_of(path) else {
            return path.to_string();
        };
        let list = item.around.full_path(&item.repeat.list);
        let names = path.rest.iter().map(|name| format!(".{name}"));
        format!("{list}.{}{}", item.index, names.collect::<String>())
    }
}

impl Item<'_> {
    /// Tells apart items of lists that have the same name in the design.
    pub(crate) const fn list(&self) -> &Path {
        &self.repeat.list
    }

    /// Tells apart the items of a list.
    pub(crate) fn address(&self) -> usize {
        std::ptr::from_ref(self.value).addr()
    }
}
