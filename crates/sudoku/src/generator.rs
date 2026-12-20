//! Puzzle generation: fill a grid at random, then take digits away in
//! half-turn symmetric pairs for as long as the level's techniques can still
//! solve what's left.

use crate::board::{bit, candidates, digits, Values, PEERS};
use crate::solver::{Solver, Technique};
use dally_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    /// Scanning for the one place a digit can go is enough.
    Easy = 0,
    /// Also needs squares where only one digit fits.
    Medium = 1,
    /// Needs notes: locked digits, pairs, or triples.
    Hard = 2,
    /// Needs an X-wing, swordfish, or XY(Z)-wing.
    Expert = 3,
}

impl Level {
    pub fn from_u8(v: u8) -> Option<Self> {
        [Level::Easy, Level::Medium, Level::Hard, Level::Expert].into_iter().find(|&l| l as u8 == v)
    }

    /// Hardest technique a puzzle of this level may need.
    pub fn hardest(self) -> Technique {
        match self {
            Level::Easy => Technique::HiddenSingle,
            Level::Medium => Technique::NakedSingle,
            Level::Hard => Technique::HiddenTriple,
            Level::Expert => Technique::XyzWing,
        }
    }

    /// Techniques that must not be enough, or the puzzle belongs a level down.
    pub fn too_easy(self) -> Option<Technique> {
        match self {
            Level::Easy => None,
            Level::Medium => Some(Level::Easy.hardest()),
            Level::Hard => Some(Level::Medium.hardest()),
            Level::Expert => Some(Level::Hard.hardest()),
        }
    }

    /// Stop removing digits here, so the gentler levels don't feel sparse.
    fn fewest_givens(self) -> usize {
        match self {
            Level::Easy => 36,
            Level::Medium => 30,
            Level::Hard | Level::Expert => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Puzzle {
    pub givens: Values,
    pub solution: Values,
}

pub fn generate(level: Level, rng: &mut Rng) -> Puzzle {
    loop {
        let solution = full_grid(rng);
        let givens = dig(&solution, level, rng);
        if level.too_easy().is_none_or(|t| !Solver::new(&givens).run(t)) {
            return Puzzle { givens, solution };
        }
    }
}

fn dig(solution: &Values, level: Level, rng: &mut Rng) -> Values {
    let mut givens = *solution;
    let mut left = 81;
    // 0..=40 covers every square once paired with its opposite, 80 - c.
    let mut order: [usize; 41] = std::array::from_fn(|c| c);
    shuffle(&mut order, rng);
    for c in order {
        let removed = if c == 40 { 1 } else { 2 };
        if left - removed < level.fewest_givens() {
            continue;
        }
        let before = givens;
        givens[c] = 0;
        givens[80 - c] = 0;
        if Solver::new(&givens).run(level.hardest()) {
            left -= removed;
        } else {
            givens = before;
        }
    }
    givens
}

fn full_grid(rng: &mut Rng) -> Values {
    fn fill(values: &mut Values, rng: &mut Rng) -> bool {
        // Most constrained square first keeps the search short.
        let marks = candidates(values);
        let Some(cell) = (0..81).filter(|&c| values[c] == 0).min_by_key(|&c| marks[c].count_ones()) else {
            return true;
        };
        let mut options: Vec<u8> = digits(marks[cell]).collect();
        shuffle(&mut options, rng);
        for d in options {
            values[cell] = d;
            if fill(values, rng) {
                return true;
            }
        }
        values[cell] = 0;
        false
    }
    let mut values = [0; 81];
    assert!(fill(&mut values, rng), "an empty grid can always be filled");
    debug_assert!((0..81).all(|c| PEERS[c].iter().all(|&p| bit(values[p]) != bit(values[c]))));
    values
}

fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below(i + 1));
    }
}
