//! Looking through every position. Even the largest set is small enough to go through all of it.

use crate::board::{Kind, Layout, GOAL, SQUARES};

/// How many of each kind of block there are besides the large one. The rest of the tray is small
/// blocks, apart from two empty squares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mix {
    pub tall: usize,
    pub wide: usize,
}

pub const EMPTY: usize = 2;

impl Mix {
    pub const fn small(self) -> usize {
        SQUARES - 4 - EMPTY - 2 * (self.tall + self.wide)
    }

    /// Every layout where the large block can go straight out.
    fn nearly(self) -> Vec<Layout> {
        fn fill(at: usize, layout: Layout, left: [usize; 3], out: &mut Vec<Layout>) {
            if at == SQUARES {
                out.extend((left == [0; 3]).then_some(layout));
                return;
            }
            if layout.empty() < EMPTY {
                return;
            }
            fill(at + 1, layout, left, out);
            for kind in [Kind::Small, Kind::Tall, Kind::Wide] {
                let mut left = left;
                if let (Some(fewer), Some(layout)) = (left[kind as usize].checked_sub(1), layout.with(kind, at)) {
                    left[kind as usize] = fewer;
                    fill(at + 1, layout, left, out);
                }
            }
        }
        let mut out = Vec::new();
        let large = Layout::new([(Kind::Large, GOAL)]).expect("it fits");
        fill(0, large, [self.small(), self.tall, self.wide], &mut out);
        // Those are at the opening. It can also be above it, with nothing in between.
        for i in 0..out.len() {
            let (layout, slides) = (out[i], out[i].slides(Kind::Large, GOAL));
            out.extend(slides.ends().map(|to| layout.slid(Kind::Large, GOAL, to)).filter(|l| l.way_is_clear()));
        }
        out
    }
}

/// A set of layouts, faster than the standard one. A layout is never 0.
struct Seen {
    slots: Vec<u64>,
    len: usize,
}

impl Seen {
    fn new() -> Self {
        Seen { slots: vec![0; 1 << 12], len: 0 }
    }

    /// Where it is, or where it would go.
    fn slot(slots: &[u64], bits: u64) -> usize {
        let mask = slots.len() - 1;
        let mut i = (bits.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize & mask;
        while slots[i] != 0 && slots[i] != bits {
            i = (i + 1) & mask;
        }
        i
    }

    /// Whether it's new.
    fn insert(&mut self, layout: Layout) -> bool {
        let i = Self::slot(&self.slots, layout.0);
        if self.slots[i] != 0 {
            return false;
        }
        self.slots[i] = layout.0;
        self.len += 1;
        if self.len * 2 > self.slots.len() {
            let mut slots = vec![0; self.slots.len() * 4];
            for &bits in self.slots.iter().filter(|&&bits| bits != 0) {
                let i = Self::slot(&slots, bits);
                slots[i] = bits;
            }
            self.slots = slots;
        }
        true
    }
}

/// Every board that can be solved in so many moves, for one mix of blocks, by the fewest it takes
/// before the last one. The last is always the large block going straight out.
pub struct Boards {
    /// Those that take no moves come first, then those that take one, and so on.
    all: Vec<Layout>,
    /// Where each number of moves begins in `all`, and then where the last one ends.
    begins: Vec<usize>,
}

impl Boards {
    /// Work back from every layout with only the last move to go. Every slide can be reversed, so
    /// the moves away from one are the moves back to it. It stops at those that take `most`.
    pub fn new(mix: Mix, most: usize) -> Self {
        let mut all = mix.nearly();
        let mut seen = Seen::new();
        all.iter().for_each(|&layout| _ = seen.insert(layout));
        let mut begins = vec![0];
        let mut from = 0;
        while from < all.len() {
            let to = all.len();
            begins.push(to);
            if begins.len() > most + 1 {
                break;
            }
            for i in from..to {
                all[i].next(|next| {
                    if seen.insert(next) {
                        all.push(next);
                    }
                });
            }
            from = to;
        }
        Boards { all, begins }
    }

    /// The most moves that any of them takes.
    pub fn most(&self) -> usize {
        self.begins.len().saturating_sub(2)
    }

    /// Those that take at least `low` moves, and at most `high`.
    pub fn taking(&self, low: usize, high: usize) -> &[Layout] {
        let end = (high + 1).min(self.begins.len() - 1);
        &self.all[self.begins[low.min(end)]..self.begins[end]]
    }
}

/// A shortest way to where the large block can go straight out, as each layout along it, starting
/// with this one. `None` if there isn't one. Going out from there is one more move.
pub fn way_out(from: Layout) -> Option<Vec<Layout>> {
    let mut seen = Seen::new();
    seen.insert(from);
    // Each with where it came from.
    let mut all = vec![(from, 0)];
    let mut i = 0;
    while i < all.len() {
        let layout = all[i].0;
        if layout.way_is_clear() {
            let mut way = vec![layout];
            while i != 0 {
                i = all[i].1;
                way.push(all[i].0);
            }
            way.reverse();
            return Some(way);
        }
        layout.next(|next| {
            if seen.insert(next) {
                all.push((next, i));
            }
        });
        i += 1;
    }
    None
}
