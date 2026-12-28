//! Looking through every position that can be reached from another.

use crate::board::{Layout, Mover, Tray};

/// Layouts in the order they were found, and a quick way to tell which those are.
struct Found {
    all: Vec<Layout>,
    /// One more than the index in `all`, by a hash of the layout. 0 is unused.
    slots: Vec<u32>,
}

impl Found {
    fn new() -> Self {
        Found { all: Vec::new(), slots: vec![0; 1 << 12] }
    }

    /// Where it is, or where it would go.
    fn slot(&self, layout: Layout) -> usize {
        let mask = self.slots.len() - 1;
        let mut i = (layout.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize & mask;
        while self.slots[i] != 0 && self.all[self.slots[i] as usize - 1] != layout {
            i = (i + 1) & mask;
        }
        i
    }

    /// Its index, if it's here.
    fn get(&self, layout: Layout) -> Option<usize> {
        (self.slots[self.slot(layout)] as usize).checked_sub(1)
    }

    /// Whether it's new.
    fn insert(&mut self, layout: Layout) -> bool {
        let i = self.slot(layout);
        if self.slots[i] != 0 {
            return false;
        }
        self.all.push(layout);
        self.slots[i] = self.all.len() as u32;
        if self.all.len() * 2 > self.slots.len() {
            self.slots = vec![0; self.slots.len() * 4];
            for n in 0..self.all.len() {
                let i = self.slot(self.all[n]);
                self.slots[i] = n as u32 + 1;
            }
        }
        true
    }
}

/// Every layout that can be reached from one, and how far each is from being solved.
pub struct Reach {
    /// Those with only the last move to go come first, then those with two, and so on.
    sorted: Vec<Layout>,
    /// Where each number of moves begins in `sorted`, and then where the last one ends.
    begins: Vec<usize>,
}

impl Reach {
    /// `None` if there are more than `limit`, or none can be solved.
    pub fn new(tray: Tray, from: Layout, limit: usize) -> Option<Self> {
        let mover = Mover::new(tray);
        let mut found = Found::new();
        found.insert(from);
        let mut i = 0;
        while i < found.all.len() {
            if found.all.len() > limit {
                return None;
            }
            mover.next(found.all[i], |next| _ = found.insert(next));
            i += 1;
        }
        // Work back from every one with only the last move to go. Every slide can be reversed, so
        // the moves away from one are the moves back to it.
        let mut seen = vec![false; found.all.len()];
        let mut order: Vec<u32> = (0..found.all.len()).filter(|&i| mover.done(found.all[i])).map(|i| i as u32).collect();
        order.iter().for_each(|&i| seen[i as usize] = true);
        let mut begins = vec![0];
        let mut from = 0;
        while from < order.len() {
            let to = order.len();
            begins.push(to);
            for i in from..to {
                mover.next(found.all[order[i] as usize], |next| {
                    let next = found.get(next).expect("it can be reached");
                    if !std::mem::replace(&mut seen[next], true) {
                        order.push(next as u32);
                    }
                });
            }
            from = to;
        }
        (!order.is_empty()).then(|| Reach { sorted: order.iter().map(|&i| found.all[i as usize]).collect(), begins })
    }

    /// How many there are.
    #[allow(clippy::len_without_is_empty)] // it never is
    pub fn len(&self) -> usize {
        self.sorted.len()
    }

    /// The most moves that any of them takes.
    pub fn most(&self) -> usize {
        self.begins.len() - 1
    }

    /// Those that take exactly so many moves, the last one included.
    pub fn taking(&self, moves: usize) -> &[Layout] {
        match moves {
            0 => &[],
            _ if moves > self.most() => &[],
            _ => &self.sorted[self.begins[moves - 1]..self.begins[moves]],
        }
    }
}

/// A shortest way to where the main block can go straight out, as each layout along it, starting
/// with this one. `None` if there isn't one. Going out from there is one more move.
pub fn way_out(tray: Tray, from: Layout) -> Option<Vec<Layout>> {
    let mover = Mover::new(tray);
    let mut found = Found::new();
    found.insert(from);
    // Where each came from.
    let mut before = vec![0];
    let mut i = 0;
    while i < found.all.len() {
        let layout = found.all[i];
        if mover.done(layout) {
            let mut way = vec![layout];
            while i != 0 {
                i = before[i] as usize;
                way.push(found.all[i]);
            }
            way.reverse();
            return Some(way);
        }
        mover.next(layout, |next| {
            if found.insert(next) {
                before.push(i as u32);
            }
        });
        i += 1;
    }
    None
}
