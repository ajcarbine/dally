//! Finds a way to clear what's left, or that there isn't one.
//!
//! Once it's settled which tile goes with which, the order hardly matters: a
//! free tile stays free, so taking any free pair never hurts. That leaves only
//! the kinds with four tiles, which can pair up in three ways. The search is
//! over those, and never over the order of moves.

use crate::stack::{Pair, Stack, Tiles, MAX};

/// The three ways to pair four tiles.
const WAYS: [[(usize, usize); 2]; 3] = [[(0, 1), (2, 3)], [(0, 2), (1, 3)], [(0, 3), (1, 2)]];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Pairs that clear the board, in order.
    Clears(Vec<Pair>),
    /// Nothing does.
    Stuck,
    /// It looked as far as it was allowed to.
    Unknown,
}

struct Solver<'a> {
    stack: &'a Stack,
    left: Tiles,
    /// The tiles each could still pair with.
    mates: [Tiles; MAX],
    /// Tries left.
    limit: usize,
}

/// `kinds` says which tiles match, and has none, two, or four of each left.
pub fn solve(stack: &Stack, kinds: &[usize], left: Tiles, limit: usize) -> Outcome {
    let mut mates = [Tiles::default(); MAX];
    let mut fours = Vec::new();
    for k in 0..=kinds.iter().copied().max().unwrap_or(0) {
        let same: Vec<usize> = left.iter().filter(|&i| kinds[i] == k).collect();
        for &i in &same {
            mates[i] = same.iter().copied().filter(|&j| j != i).collect();
        }
        if let &[a, b, c, d] = &same[..] {
            fours.push([a, b, c, d]);
        }
    }
    let mut solver = Solver { stack, left, mates, limit };
    if !solver.could_clear() {
        return Outcome::Stuck;
    }
    match solver.settle(fours) {
        Some(true) => Outcome::Clears(solver.order()),
        Some(false) => Outcome::Stuck,
        None => Outcome::Unknown,
    }
}

impl Solver<'_> {
    /// Whether the board clears if a tile can go as soon as it and any of its
    /// mates have come free, even a mate that has gone with another. If not,
    /// there's no way to clear it. Once every tile has one mate, this is exact.
    fn could_clear(&self) -> bool {
        let mut left = self.left;
        // Free now, or already gone.
        let mut open = Tiles::default();
        loop {
            let mut changed = false;
            for i in left.iter() {
                if !open.has(i) {
                    if !self.stack.free(i, &left) {
                        continue;
                    }
                    open.add(i);
                    changed = true;
                }
                if self.mates[i].meets(&open) {
                    left.remove(i);
                    changed = true;
                }
            }
            if left.is_empty() || !changed {
                return left.is_empty();
            }
        }
    }

    fn pair_up(&mut self, four: [usize; 4], way: usize) {
        for (a, b) in WAYS[way] {
            self.mates[four[a]] = Tiles::from_iter([four[b]]);
            self.mates[four[b]] = Tiles::from_iter([four[a]]);
        }
    }

    fn unpair(&mut self, four: [usize; 4]) {
        for i in four {
            self.mates[i] = four.into_iter().filter(|&j| j != i).collect();
        }
    }

    /// Settle how each of these pairs up. `None` if the limit ran out.
    fn settle(&mut self, mut fours: Vec<[usize; 4]>) -> Option<bool> {
        let mut settled = Vec::new();
        let result = self.settle_all(&mut fours, &mut settled);
        if result != Some(true) {
            settled.into_iter().for_each(|four| self.unpair(four));
        }
        result
    }

    fn settle_all(&mut self, fours: &mut Vec<[usize; 4]>, settled: &mut Vec<[usize; 4]>) -> Option<bool> {
        // Settle whatever has only one way left, for as long as that turns up more.
        let mut fewest: Option<(usize, Vec<usize>)> = None;
        let mut at = 0;
        let mut since = 0;
        while since < fours.len() {
            at %= fours.len();
            let four = fours[at];
            let mut ways = Vec::new();
            for way in 0..WAYS.len() {
                self.limit = self.limit.checked_sub(1)?;
                self.pair_up(four, way);
                if self.could_clear() {
                    ways.push(way);
                }
            }
            self.unpair(four);
            match ways[..] {
                [] => return Some(false),
                [way] => {
                    self.pair_up(four, way);
                    settled.push(four);
                    fours.swap_remove(at);
                    fewest = None;
                    since = 0;
                }
                _ => {
                    if fewest.as_ref().is_none_or(|(_, w)| ways.len() < w.len()) {
                        fewest = Some((at, ways));
                    }
                    at += 1;
                    since += 1;
                }
            }
        }
        let Some((at, ways)) = fewest else { return Some(true) };
        let four = fours.swap_remove(at);
        settled.push(four);
        for way in ways {
            self.pair_up(four, way);
            if self.settle(fours.clone())? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The moves, once every tile has one mate. Tiles highest up go first.
    fn order(&self) -> Vec<Pair> {
        let mut left = self.left;
        let mut out = Vec::new();
        while !left.is_empty() {
            let free = self.stack.free_tiles(&left);
            let height = |p: &Pair| p.tiles().map(|i| self.stack.spots()[i].z as u32).iter().sum::<u32>();
            let next = free
                .iter()
                .flat_map(|i| self.mates[i].iter().filter(move |&j| i < j && free.has(j)).map(move |j| Pair::new(i, j)))
                .max_by_key(height)
                .expect("could_clear is exact by now");
            next.tiles().into_iter().for_each(|i| left.remove(i));
            out.push(next);
        }
        out
    }
}
