//! Makes grids at random until the solver can finish one.

use crate::grid::{Grid, KEEP, OUT};
use crate::solver::{Level, Solver};
use dally_rng::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub grid: Grid,
    /// Numbers go from 1 to this.
    pub top: usize,
    pub level: Level,
    /// `OUT` or `KEEP` for every square.
    pub solution: Vec<u8>,
}

/// A grid at random. `None` if a line keeps everything or nothing, which would
/// give it away.
fn attempt(size: usize, top: usize, rng: &mut Rng) -> Option<(Grid, Vec<u8>)> {
    let solution: Vec<u8> = (0..size * size).map(|_| if rng.below(2) == 0 { OUT } else { KEEP }).collect();
    let numbers = (0..size * size).map(|_| 1 + rng.below(top) as u8).collect();
    let grid = Grid::new(size, numbers, &solution);
    let mixed = |l: usize| [OUT, KEEP].iter().all(|m| grid.line(l).any(|c| solution[c] == *m));
    (0..size * 2).all(mixed).then_some((grid, solution))
}

/// A puzzle that needs exactly this level.
pub fn generate(size: usize, top: usize, level: Level, rng: &mut Rng) -> Puzzle {
    loop {
        let Some((grid, solution)) = attempt(size, top, rng) else { continue };
        if Solver::new(&grid).level() == Some(level) {
            return Puzzle { grid, top, level, solution };
        }
    }
}
