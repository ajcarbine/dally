//! Makes grids at random until the solver can finish one.

use crate::grid::{Grid, Op, KEEP, OUT};
use crate::solver::{Level, Solver};
use dally_rng::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub grid: Grid,
    /// The highest number it could have.
    pub top: usize,
    pub level: Level,
    /// `OUT` or `KEEP` for every square.
    pub solution: Vec<u8>,
}

/// The highest total when multiplying, to keep them short enough for the board,
/// and for a person to take apart.
pub const HIGHEST: u32 = 999;

/// How often a number comes up when multiplying. A 5 or a 7 gives itself away,
/// since either it divides the total or it doesn't. The common ones share their
/// factors, so there are several ways to make a total.
fn weight(number: usize) -> usize {
    match number {
        2 | 3 | 4 | 6 => 5,
        12 => 3,
        _ => 1,
    }
}

/// The numbers to pick from, each as many times as its weight.
fn pool(op: Op, top: usize) -> Vec<u8> {
    let times = |n| if op == Op::Multiply { weight(n) } else { 1 };
    (op.lowest()..=top).flat_map(|n| std::iter::repeat_n(n as u8, times(n))).collect()
}

/// A grid at random. `None` if a line keeps everything or nothing, which would
/// give it away, or if a total is too high.
fn attempt(op: Op, size: usize, pool: &[u8], rng: &mut Rng) -> Option<(Grid, Vec<u8>)> {
    // Fewer stay when multiplying, or most grids would have a total that's too high.
    let (out, of) = if op == Op::Multiply { (3, 5) } else { (1, 2) };
    let solution: Vec<u8> = (0..size * size).map(|_| if rng.below(of) < out { OUT } else { KEEP }).collect();
    let numbers = (0..size * size).map(|_| pool[rng.below(pool.len())]).collect();
    let grid = Grid::new(op, size, numbers, &solution);
    if op == Op::Multiply && grid.totals.iter().any(|&t| t > HIGHEST) {
        return None;
    }
    let mixed = |l: usize| [OUT, KEEP].iter().all(|m| grid.line(l).any(|c| solution[c] == *m));
    (0..size * 2).all(mixed).then_some((grid, solution))
}

/// A puzzle that needs exactly this level.
pub fn generate(op: Op, size: usize, top: usize, level: Level, rng: &mut Rng) -> Puzzle {
    let pool = pool(op, top);
    loop {
        let Some((grid, solution)) = attempt(op, size, &pool, rng) else { continue };
        if Solver::new(&grid).level() == Some(level) {
            return Puzzle { grid, top, level, solution };
        }
    }
}
