//! The board and its rules. Hollows are numbered the way stones are sown, counterclockwise: 0 to 5
//! are the first side's pits and 6 is its store, then 7 to 12 and 13 are the other side's.

/// Pits on each side.
pub const PITS: usize = 6;
/// Every pit, and both stores.
pub const HOLLOWS: usize = 2 * (PITS + 1);

/// A side's store.
pub const fn store(side: usize) -> usize {
    side * (PITS + 1) + PITS
}
/// The hollow that's a side's pit, counting from 0 toward its store.
pub const fn hollow(side: usize, pit: usize) -> usize {
    side * (PITS + 1) + pit
}
/// The pit across from this one.
pub const fn across(hollow: usize) -> usize {
    2 * PITS - hollow
}

/// What came of sowing from a pit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sown {
    /// The hollow the last stone landed in.
    pub last: usize,
    /// Stones captured, with the last one sown among them, or 0.
    pub captured: u8,
    /// Whether the same side goes again.
    pub again: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Board(pub [u8; HOLLOWS]);

impl Board {
    pub fn new(stones: u8) -> Self {
        Board(std::array::from_fn(|i| if i == store(0) || i == store(1) { 0 } else { stones }))
    }

    pub fn total(&self) -> u32 {
        self.0.iter().map(|&n| u32::from(n)).sum()
    }
    pub fn stones(&self, side: usize, pit: usize) -> u8 {
        self.0[hollow(side, pit)]
    }
    pub fn stored(&self, side: usize) -> u8 {
        self.0[store(side)]
    }
    fn is_empty(&self, side: usize) -> bool {
        (0..PITS).all(|pit| self.stones(side, pit) == 0)
    }
    /// Nobody has anything left to sow. The last stones are put away as soon as one side runs out,
    /// so that empties both.
    pub fn over(&self) -> bool {
        self.is_empty(0) && self.is_empty(1)
    }

    /// Where each stone in a pit would land, in order.
    pub fn path(&self, side: usize, pit: usize) -> impl Iterator<Item = usize> + use<> {
        let skip = store(1 - side);
        let after = (1..).map(move |i| (hollow(side, pit) + i) % HOLLOWS);
        after.filter(move |&h| h != skip).take(self.stones(side, pit).into())
    }

    /// Sow from a pit. `None`, with nothing changed, if it's empty.
    pub fn sow(&mut self, side: usize, pit: usize) -> Option<Sown> {
        let last = self.path(side, pit).last()?;
        let path = self.path(side, pit);
        self.0[hollow(side, pit)] = 0;
        for h in path {
            self.0[h] += 1;
        }
        let mut captured = 0;
        // Its own pit, and there was nothing in it.
        if (hollow(side, 0)..store(side)).contains(&last) && self.0[last] == 1 && self.0[across(last)] > 0 {
            captured = 1 + self.0[across(last)];
            self.0[last] = 0;
            self.0[across(last)] = 0;
            self.0[store(side)] += captured;
        }
        if self.is_empty(0) || self.is_empty(1) {
            self.put_away();
        }
        Some(Sown { last, captured, again: last == store(side) && !self.over() })
    }

    /// Each side keeps the stones left in its own pits.
    fn put_away(&mut self) {
        for side in 0..2 {
            for pit in 0..PITS {
                self.0[store(side)] += std::mem::take(&mut self.0[hollow(side, pit)]);
            }
        }
    }
}
