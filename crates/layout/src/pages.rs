//! Where the pages are on the endless page that content is laid out on.

use document::Dimension;

use crate::tree::Block;

/// Differences below this many points are rounding noise near the start.
const TOLERANCE: f32 = 0.01;

/// Every position is rounded to 24 binary digits, and a sum of several of them
/// can be off by a few times the last one.
const ROUNDING: f32 = 4.0 * f32::EPSILON;

pub(crate) const PAGE_LIMIT: usize = 100_000;

/// How far two equal positions can be apart because of rounding. It grows with
/// the distance from the start, because large numbers have fewer decimals.
pub(crate) fn tolerance_at(y: f32) -> f32 {
    TOLERANCE.max(y.abs() * ROUNDING)
}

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
        let index = ((y + tolerance_at(y)) / self.height).max(0.0) as usize;
        index.min(PAGE_LIMIT)
    }

    /// The page that holds the last part of something that ends at `bottom`.
    pub(crate) fn last_index_before(self, bottom: f32) -> usize {
        self.index_at(bottom - 2.0 * tolerance_at(bottom))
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
        let tolerance = tolerance_at(y);
        y <= self.start + tolerance || (y - self.top_of(self.index_at(y))).abs() <= tolerance
    }

    pub(crate) fn fits(self, y: f32, height: f32) -> bool {
        y + height <= self.next_top(y) + tolerance_at(y)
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
            // Rounding can leave `y` a little above the page that it belongs to.
            y.max(self.top_of(self.index_at(y)))
        } else {
            self.next_top(y)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PAGE_LIMIT, Pages};

    /// Moves a number by the smallest possible steps.
    fn nudge(y: f32, steps: i32) -> f32 {
        f32::from_bits(y.to_bits().saturating_add_signed(steps))
    }

    #[test]
    fn a_page_starts_at_its_top_in_spite_of_rounding() {
        let mut height = 36.0;
        while height <= 14_400.0 {
            let pages = Pages::new(height);
            for index in 1..PAGE_LIMIT {
                for steps in -2..=2 {
                    let y = nudge(pages.top_of(index), steps);
                    assert_eq!(pages.index_at(y), index, "{y} with pages of {height}");
                }
            }
            height = height * 1.37 + 0.013_7;
        }
    }

    #[test]
    fn content_near_the_end_of_a_page_fits_or_starts_at_the_next_top() {
        for height in [283.464_57, 728.504, 841.889_8, 1_190.551_1] {
            let pages = Pages::new(height);
            for index in (1..PAGE_LIMIT).step_by(7) {
                let top = pages.top_of(index);
                for y in [nudge(top, -2), top - 5.0, top - height / 2.0] {
                    let placed = pages.make_room(y, 10.0);
                    assert!(placed >= y, "{y} with pages of {height}");
                    if placed > y {
                        assert_eq!(placed.to_bits(), top.to_bits(), "{y} with {height}");
                    }
                }
            }
        }
    }
}
