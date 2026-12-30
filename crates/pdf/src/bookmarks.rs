//! Writes the outline that viewers show beside the pages.

use layout::PaintedBookmark;
use pdf_writer::{Finish, Ref, TextStr};

use crate::objects::ObjectWriter;

/// All bookmarks of the document, in reading order.
#[derive(Default)]
pub(crate) struct Bookmarks(Vec<Entry>);

struct Entry {
    level: u8,
    title: String,
    page: Ref,
    /// Where the heading starts, from the bottom of the page.
    y: f32,
}

/// The entries around one entry, as places in the list.
#[derive(Clone, Copy, Default)]
struct Relations {
    parent: Option<usize>,
    previous: Option<usize>,
    next: Option<usize>,
    first_child: Option<usize>,
    last_child: Option<usize>,
    /// How many entries are below this one on any level.
    descendants: i32,
}

impl Bookmarks {
    pub(crate) fn add(&mut self, bookmark: PaintedBookmark, page: Ref, y: f32) {
        self.0.push(Entry {
            level: bookmark.level as u8,
            title: bookmark.title,
            page,
            y,
        });
    }

    /// Returns the number of the outline, or nothing if there are no bookmarks.
    pub(crate) fn write(&self, pdf: &mut ObjectWriter, next: &mut Ref) -> Option<Ref> {
        if self.0.is_empty() {
            return None;
        }
        let root = next.bump();
        let ids: Vec<Ref> = self.0.iter().map(|_| next.bump()).collect();
        let levels: Vec<u8> = self.0.iter().map(|entry| entry.level).collect();
        let (relations, top_level) = relate(&levels);

        for ((entry, relations), &id) in self.0.iter().zip(&relations).zip(&ids) {
            let mut item = pdf.object().outline_item(id);
            item.title(TextStr(&entry.title));
            item.parent(relations.parent.map_or(root, |parent| ids[parent]));
            if let Some(previous) = relations.previous {
                item.prev(ids[previous]);
            }
            if let Some(next) = relations.next {
                item.next(ids[next]);
            }
            if let (Some(first), Some(last)) = (relations.first_child, relations.last_child) {
                item.first(ids[first]);
                item.last(ids[last]);
                item.count(relations.descendants);
            }
            item.dest().page(entry.page).xyz(0.0, entry.y, None);
            item.finish();
        }

        let mut outline = pdf.object().outline(root);
        if let (Some(first), Some(last)) = (top_level.first_child, top_level.last_child) {
            outline.first(ids[first]);
            outline.last(ids[last]);
        }
        outline.count(top_level.descendants);
        Some(root)
    }
}

/// Builds a tree from heading levels. A heading belongs to the closest one
/// before it with a higher rank, even if a level is skipped.
fn relate(levels: &[u8]) -> (Vec<Relations>, Relations) {
    let mut relations = vec![Relations::default(); levels.len()];
    let mut root = Relations::default();
    let mut open: Vec<usize> = Vec::new();
    for (index, &level) in levels.iter().enumerate() {
        while open.pop_if(|&mut last| levels[last] >= level).is_some() {}
        let parent = open.last().copied();
        for &ancestor in &open {
            relations[ancestor].descendants += 1;
        }
        root.descendants += 1;

        let around = parent.map_or(&mut root, |parent| &mut relations[parent]);
        let previous = around.last_child.replace(index);
        around.first_child.get_or_insert(index);
        if let Some(previous) = previous {
            relations[previous].next = Some(index);
        }
        relations[index].parent = parent;
        relations[index].previous = previous;
        open.push(index);
    }
    (relations, root)
}

#[cfg(kani)]
mod proofs {
    use super::relate;

    const COUNT: usize = 4;

    #[kani::proof]
    #[kani::unwind(6)]
    fn bookmarks_are_a_tree() {
        let levels: [u8; COUNT] = kani::any();
        let (relations, root) = relate(&levels);
        assert_eq!(root.descendants, 4);
        assert_eq!(root.first_child, Some(0));

        let index: usize = kani::any();
        kani::assume(index < COUNT);
        let entry = relations[index];
        if let Some(parent) = entry.parent {
            assert!(parent < index && levels[parent] < levels[index]);
        }
        if let Some(next) = entry.next {
            assert!(next > index);
            assert_eq!(relations[next].previous, Some(index));
            assert_eq!(relations[next].parent, entry.parent);
        } else {
            let around = entry.parent.map_or(root, |parent| relations[parent]);
            assert_eq!(around.last_child, Some(index));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::relate;

    #[test]
    fn headings_belong_to_the_one_with_a_higher_rank_before_them() {
        let (relations, root) = relate(&[1, 2, 2, 4, 3, 1, 3]);
        let parents: Vec<_> = relations.iter().map(|entry| entry.parent).collect();
        assert_eq!(
            parents,
            [None, Some(0), Some(0), Some(2), Some(2), None, Some(5)]
        );
        let next: Vec<_> = relations.iter().map(|entry| entry.next).collect();
        assert_eq!(next, [Some(5), Some(2), None, Some(4), None, None, None]);
        let counts: Vec<_> = relations.iter().map(|entry| entry.descendants).collect();
        assert_eq!(counts, [4, 0, 2, 0, 0, 1, 0]);
        assert_eq!(
            (root.first_child, root.last_child, root.descendants),
            (Some(0), Some(5), 7)
        );
    }

    #[test]
    fn the_first_heading_can_have_any_level() {
        let (relations, _) = relate(&[3, 1, 2]);
        let parents: Vec<_> = relations.iter().map(|entry| entry.parent).collect();
        assert_eq!(parents, [None, None, Some(1)]);
    }
}
