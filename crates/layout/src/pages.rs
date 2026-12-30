//! Where the pages are on the endless page that content is laid out on.

use document::Dimension;

use crate::tree::Block;

/// Differences below this many points are rounding noise.
pub(crate) const TOLERANCE: f32 = 0.01;

pub(crate) const PAGE_LIMIT: usize = 100_000;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pages {
    pub(crate) height: f32,
    /// Where the first component starts. Nothing is above it on the first page.
    pub(crate) start: f32,
}

impl Pages {
    pub(crate) const fn new(height: f32) -> Self {
        Self { height, start: 0.0 }
    }

    pub(crate) const fn endless() -> Self {
        Self::new(f32::MAX)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn index_at(self, y: f32) -> usize {
        let index = ((y + TOLERANCE) / self.height).max(0.0) as usize;
        index.min(PAGE_LIMIT)
    }

    /// The page that holds the last part of something that ends at `bottom`.
    pub(crate) fn last_index_before(self, bottom: f32) -> usize {
        self.index_at(bottom - 2.0 * TOLERANCE)
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn top_of(self, index: usize) -> f32 {
        index as f32 * self.height
    }

    /// The page that an absolute block belongs to. A block between the top and the
    /// bottom of another one continues on other pages with it and has none.
    pub(crate) fn home_of(self, block: &Block<'_>) -> Option<usize> {
        if !block.is_out_of_flow() || block.is_stretched() {
            return None;
        }
        let inset = block.style.inset;
        Some(match (inset.top, inset.bottom) {
            (Dimension::Auto, Dimension::Length(distance)) => {
                self.last_index_before(block.bottom() + distance.points())
            }
            _ => self.index_at(block.y),
        })
    }

    pub(crate) fn next_top(self, y: f32) -> f32 {
        // Past the last possible page, nothing moves back up.
        self.top_of(self.index_at(y) + 1).max(y)
    }

    pub(crate) fn is_top(self, y: f32) -> bool {
        y <= self.start + TOLERANCE || (y - self.top_of(self.index_at(y))).abs() <= TOLERANCE
    }

    pub(crate) fn fits(self, y: f32, height: f32) -> bool {
        y + height <= self.next_top(y) + TOLERANCE
    }

    pub(crate) fn can_hold(self, height: f32) -> bool {
        height <= self.height + TOLERANCE
    }

    /// Heights of more than a page do not count, because no other place is better for them.
    pub(crate) fn tallest_that_fits(self, heights: impl Iterator<Item = f32>) -> f32 {
        heights
            .filter(|&height| self.can_hold(height))
            .fold(0.0, f32::max)
    }

    /// Moves `y` to the next page if `height` does not fit below it but fits on a whole page.
    pub(crate) fn make_room(self, y: f32, height: f32) -> f32 {
        if self.fits(y, height) || !self.can_hold(height) {
            y
        } else {
            self.next_top(y)
        }
    }
}
