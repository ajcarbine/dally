//! Places walls and bulbs at random, then takes numbers away for as long as the
//! solver can still finish.

use crate::grid::{Grid, Set, Square};
use crate::solver::{Level, Solver};
use dally_rng::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub grid: Grid,
    pub level: Level,
    /// Where the bulbs go.
    pub solution: Set,
}

/// A puzzle that needs exactly this level. `None` if the size is out of range.
pub fn generate(w: usize, h: usize, level: Level, rng: &mut Rng) -> Option<Puzzle> {
    loop {
        let Some(mut grid) = build(w, h, rng)? else { continue };
        let solution = place(&grid, rng);
        for c in 0..w * h {
            if grid.squares[c] != Square::Open {
                grid.squares[c] = Square::Wall(Some((grid.sides[c] & solution).len() as u8));
            }
        }
        if Solver::new(&grid).solve(level).is_none() {
            continue;
        }
        strip(&mut grid, level, rng);
        // It might turn out easier than it was asked to be.
        if Solver::new(&grid).level().is_some_and(|(found, _)| found == level) {
            return Some(Puzzle { grid, level, solution });
        }
    }
}

/// Walls in a symmetrical pattern. The inner `None` is a pattern that won't do.
fn build(w: usize, h: usize, rng: &mut Rng) -> Option<Option<Grid>> {
    let turn = |c: usize| w * h - 1 - c;
    let flip = |c: usize| c / w * w + w - 1 - c % w;
    // Half of them look the same upside down, and the rest in a mirror.
    let turned = rng.below(2) == 0;
    let walls = w * h * (18 + rng.below(9)) / 100;
    let mut squares = vec![Square::Open; w * h];
    while squares.iter().filter(|&&s| s != Square::Open).count() < walls {
        let c = rng.below(w * h);
        squares[c] = Square::Wall(None);
        squares[if turned { turn(c) } else { flip(c) }] = Square::Wall(None);
    }
    let grid = Grid::new(w, h, squares)?;
    // A square walled in on every side has to have a bulb, which isn't much of a puzzle.
    let alone = grid.open.iter().any(|c| grid.sides[c].is_empty());
    Some((!alone).then_some(grid))
}

/// Bulbs in dark squares at random, until there are none.
fn place(grid: &Grid, rng: &mut Rng) -> Set {
    let mut bulbs = Set::default();
    let mut dark = grid.open;
    for c in shuffled(grid.open, rng) {
        if dark.contains(c) {
            bulbs.insert(c);
            dark = dark - grid.reach[c];
        }
    }
    bulbs
}

/// Take numbers away for as long as the solver can still finish.
fn strip(grid: &mut Grid, level: Level, rng: &mut Rng) {
    let walls = grid.numbers().map(|(wall, _)| wall).collect();
    for wall in shuffled(walls, rng) {
        let number = std::mem::replace(&mut grid.squares[wall], Square::Wall(None));
        if Solver::new(grid).solve(level).is_none() {
            grid.squares[wall] = number;
        }
    }
}

fn shuffled(squares: Set, rng: &mut Rng) -> Vec<usize> {
    let mut order: Vec<usize> = squares.iter().collect();
    for i in (1..order.len()).rev() {
        order.swap(i, rng.below(i + 1));
    }
    order
}
