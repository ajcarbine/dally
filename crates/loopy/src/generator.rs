//! Draws a loop at random, then takes numbers away for as long as the solver can still finish.

use crate::grid::{Grid, Shape};
use crate::solver::{Clue, Level, Solver, LINE, NONE};
use dally_rng::Rng;

#[derive(Clone, Debug)]
pub struct Puzzle {
    pub grid: Grid,
    pub level: Level,
    pub clues: Vec<Clue>,
    /// `LINE` or `NONE` for every edge.
    pub solution: Vec<u8>,
}

/// Loops to try before settling for an easier puzzle.
const TRIES: usize = 400;

/// A puzzle that needs exactly this level, or as near as the grid gets.
pub fn generate(shape: Shape, level: Level, rng: &mut Rng) -> Option<Puzzle> {
    let grid = Grid::new(shape)?;
    let mut best: Option<(Level, Vec<Clue>, Vec<u8>)> = None;
    for _ in 0..TRIES {
        let solution = draw(&grid, rng);
        let solver = Solver::new(&grid);
        let Some(clues) = strip(&grid, &solver, &solution, level, rng) else { continue };
        let found = solver.level(&clues)?;
        let done = found == level;
        if best.as_ref().is_none_or(|b| found > b.0) {
            best = Some((found, clues, solution));
        }
        if done {
            break;
        }
    }
    let (level, clues, solution) = best?;
    Some(Puzzle { grid, level, clues, solution })
}

/// How many lines each face has.
pub fn count(grid: &Grid, solution: &[u8]) -> Vec<u8> {
    grid.faces.iter().map(|f| f.edges.iter().filter(|&&e| solution[e] == LINE).count() as u8).collect()
}

/// Take numbers away for as long as the solver can still finish. `None` if it can't to begin with.
fn strip(grid: &Grid, solver: &Solver, solution: &[u8], level: Level, rng: &mut Rng) -> Option<Vec<Clue>> {
    let solves = |clues: &[Clue]| solver.solve(clues, &mut vec![0; grid.edges.len()], level);
    let mut clues: Vec<Clue> = count(grid, solution).into_iter().map(Some).collect();
    if !solves(&clues) {
        return None;
    }
    for f in shuffled(clues.len(), rng) {
        let clue = clues[f].take();
        if !solves(&clues) {
            clues[f] = clue;
        }
    }
    Some(clues)
}

fn shuffled(n: usize, rng: &mut Rng) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        order.swap(i, rng.below(i + 1));
    }
    order
}

/// The edge of a region in one piece, with no holes, that never touches itself. The region
/// grows, and shrinks, one face at a time, mostly toward a longer edge, so it winds around.
fn draw(grid: &Grid, rng: &mut Rng) -> Vec<u8> {
    let n = grid.faces.len();
    let mut inside = vec![false; n + 1];
    inside[rng.below(n)] = true;
    let mut size = 1;
    // Some loops leave more of the board empty than others.
    let loose = 6 + rng.below(16);
    for round in 0..14 {
        for f in shuffled(n, rng) {
            if !flips(grid, &inside, f) || (inside[f] && size == 1) {
                continue;
            }
            let lines = grid.faces[f].edges.iter().filter(|&&e| {
                let [a, b] = grid.edges[e].faces;
                inside[a] != inside[b]
            });
            // How much longer the edge gets.
            let gain = grid.faces[f].edges.len() as i32 - 2 * lines.count() as i32;
            // Looser at first, so it spreads out.
            let odds = if gain > 0 { 100 } else if gain == 0 { 50 } else if round < 8 { 20 } else { loose };
            if rng.below(100) < odds {
                inside[f] = !inside[f];
                size = if inside[f] { size + 1 } else { size - 1 };
            }
        }
    }
    grid.edges.iter().map(|e| if inside[e.faces[0]] != inside[e.faces[1]] { LINE } else { NONE }).collect()
}

/// Whether a face can change sides and leave both in one piece, touching nowhere: going around
/// it, there's one stretch of each side.
fn flips(grid: &Grid, inside: &[bool], f: usize) -> bool {
    let face = &grid.faces[f];
    let n = face.edges.len();
    let across = |i: usize| {
        let [a, b] = grid.edges[face.edges[i % n]].faces;
        inside[if a == f { b } else { a }]
    };
    let mut turns = 0;
    for i in 0..n {
        let (before, after) = (across(i + n - 1), across(i));
        if before != after {
            turns += 1;
        } else if grid.dots[face.dots[i]].corners.iter().map(|&c| grid.corners[c].face).any(|g| g != f && inside[g] != before) {
            return false;
        }
    }
    turns == 2
}
