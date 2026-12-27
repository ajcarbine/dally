//! Galaxies are grown at random until they fill the board. Then a few at a time
//! are taken out and grown again, wherever the solver got stuck, or else where
//! they're small. A change stays unless it leaves more of the board stuck, or
//! makes it easier than it should be or full of small galaxies.

use crate::grid::{touching, Grid, MOST_DOTS, NONE};
use crate::solver::{Level, Solver};
use dally_rng::Rng;
use std::cmp::Reverse;

/// How many changes to try before starting over.
const TRIES: usize = 4000;
/// How many places to look at for the smallest galaxy.
const LOOKS: usize = 6;
/// How many squares a galaxy should have on average, or more.
const ROOMY: usize = 5;
/// A galaxy with fewer squares than this doesn't leave much to work out.
const TINY: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub grid: Grid,
    pub level: Level,
    /// The dot that has each square.
    pub solution: Vec<u8>,
}

/// A puzzle that needs exactly this level. `None` if the size is out of range.
pub fn generate(w: usize, h: usize, level: Level, rng: &mut Rng) -> Option<Puzzle> {
    Grid::new(w, h, vec![(1, 1)])?;
    // Bigger puzzles that aren't Easy should be so more than once.
    let hard = if level == Level::Easy { 0 } else { 1 + w * h / 80 };
    loop {
        let mut layout = Layout { w, h, owner: vec![NONE; w * h], galaxies: Vec::new() };
        // How good it is, the squares that the solver couldn't finish, and the board itself.
        let mut best: Option<(_, Vec<usize>, Layout)> = None;
        for _ in 0..TRIES {
            layout.grow(rng);
            let Some(grid) = layout.grid() else { break };
            let work = Solver::new(&grid).work(level);
            let stuck: Vec<usize> = (0..w * h).filter(|&c| work.owner[c] == NONE).collect();
            let found = work.uses[level as usize].min(hard);
            let extra = layout.extra();
            if stuck.is_empty() && found == hard && extra == 0 {
                return Some(Puzzle { grid, level, solution: work.owner });
            }
            let score = (Reverse(stuck.len()), 2 * found as isize - extra as isize);
            if best.as_ref().is_none_or(|(most, ..)| score >= *most) {
                best = Some((score, stuck, layout));
            }
            let (_, stuck, kept) = best.as_ref().expect("the first is always kept");
            layout = kept.clone();
            let c = if let Some(&c) = pick(stuck, rng) {
                c
            } else if layout.extra() > 0 {
                // Somewhere small, to make room for fewer that are bigger.
                let size = |c: &usize| layout.galaxies[layout.owner[*c] as usize].has.len();
                (0..LOOKS).map(|_| rng.below(w * h)).min_by_key(size).expect("it looks at a few")
            } else {
                rng.below(w * h)
            };
            let mut again = vec![false; layout.galaxies.len()];
            layout.beside(c).chain([c]).for_each(|c| again[layout.owner[c] as usize] = true);
            layout.remove(&again);
        }
    }
}

fn pick<'a, T>(from: &'a [T], rng: &mut Rng) -> Option<&'a T> {
    if from.is_empty() { None } else { from.get(rng.below(from.len())) }
}

#[derive(Clone)]
struct Galaxy {
    dot: (usize, usize),
    has: Vec<usize>,
}

#[derive(Clone)]
struct Layout {
    w: usize,
    h: usize,
    /// The galaxy on each square, or `NONE`.
    owner: Vec<u8>,
    galaxies: Vec<Galaxy>,
}

impl Layout {
    /// `None` if there were too many dots to fill the board.
    fn grid(&self) -> Option<Grid> {
        let dots = self.galaxies.iter().map(|g| g.dot).collect();
        if self.owner.contains(&NONE) { None } else { Grid::new(self.w, self.h, dots) }
    }

    /// How many more galaxies there are than there should be, and how many too many are tiny. More
    /// would make a dull puzzle.
    fn extra(&self) -> usize {
        let tiny = self.galaxies.iter().filter(|g| g.has.len() < TINY).count();
        tiny.saturating_sub(self.galaxies.len() / 5) + self.galaxies.len().saturating_sub(self.w * self.h / ROOMY + 1)
    }

    fn beside(&self, c: usize) -> impl Iterator<Item = usize> + use<> {
        let (w, h, x, y) = (self.w, self.h, c % self.w, c / self.w);
        let around = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
        around.into_iter().filter(move |&(x, y)| x < w && y < h).map(move |(x, y)| y * w + x)
    }

    fn remove(&mut self, which: &[bool]) {
        let mut renamed = vec![NONE; which.len()];
        let kept = (0..which.len()).filter(|&i| !which[i]);
        kept.enumerate().for_each(|(new, i)| renamed[i] = new as u8);
        self.owner.iter_mut().filter(|i| **i != NONE).for_each(|i| *i = renamed[*i as usize]);
        let mut i = 0;
        self.galaxies.retain(|_| {
            i += 1;
            !which[i - 1]
        });
    }

    /// Fill what's free: with new galaxies first, then by adding to those there are, and only then
    /// with tiny ones.
    fn grow(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        let free = |&(x, y): &(usize, usize)| {
            let at = |x: usize, y: usize| self.owner[y / 2 * w + x / 2] == NONE;
            at(x, y) && at(x - 1, y) && at(x, y - 1) && at(x - 1, y - 1)
        };
        let mut spots: Vec<(usize, usize)> = (1..2 * h).flat_map(|y| (1..2 * w).map(move |x| (x, y))).filter(free).collect();
        for k in (1..spots.len()).rev() {
            spots.swap(k, rng.below(k + 1));
        }
        for tiny in [false, true] {
            for &dot in &spots {
                let home = touching(w, dot);
                if home.iter().any(|&c| self.owner[c] != NONE) || self.galaxies.len() == MOST_DOTS {
                    continue;
                }
                let i = self.galaxies.len();
                home.iter().for_each(|&c| self.owner[c] = i as u8);
                self.galaxies.push(Galaxy { dot, has: home });
                self.extend(i, 4 + rng.below(w + h), rng);
                if !tiny && self.galaxies[i].has.len() < TINY {
                    let Galaxy { has, .. } = self.galaxies.pop().expect("it was just added");
                    has.iter().for_each(|&c| self.owner[c] = NONE);
                }
            }
            if !tiny {
                let first = rng.below(self.galaxies.len().max(1));
                (0..self.galaxies.len()).for_each(|k| self.extend((first + k) % self.galaxies.len(), w * h, rng));
            }
        }
    }

    /// Add squares to a galaxy at random, up to this many in all.
    fn extend(&mut self, i: usize, goal: usize, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        let (x, y) = self.galaxies[i].dot;
        let turned = |c: usize| {
            let (x, y) = (x.wrapping_sub(1 + c % w), y.wrapping_sub(1 + c / w));
            (x < w && y < h).then(|| y * w + x)
        };
        while self.galaxies[i].has.len() < goal {
            // Squares beside it that are free, and whose opposites are too.
            let free = |c: &usize| self.owner[*c] == NONE;
            let beside = self.galaxies[i].has.iter().flat_map(|&c| self.beside(c)).filter(free);
            let next: Vec<(usize, usize)> = beside.filter_map(|c| turned(c).filter(free).map(|o| (c, o))).collect();
            if next.is_empty() {
                break;
            }
            let (c, o) = next[rng.below(next.len())];
            self.galaxies[i].has.extend([c, o]);
            self.owner[c] = i as u8;
            self.owner[o] = i as u8;
        }
    }
}
