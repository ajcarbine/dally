//! Signpost generator, ported from Simon Tatham's `signpost.c`
//! (`new_game_fill` and `new_game_strip`): lay a path at random, then find a
//! small set of numbers that lets the solver finish.
//!
//! Original C code: Copyright (c) 2004-2024 Simon Tatham and contributors,
//! MIT license (see THIRD_PARTY_LICENSE-puzzles.txt).
//! Rust port: Copyright (c) 2026 We Deftly LLC, MIT license (see LICENSE).

use crate::grid::{Grid, NONE};
use crate::solver::{solve, Position};
use dally_rng::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub grid: Grid,
    /// Numbers printed on the board, 0 for none. The first and last always are.
    pub givens: Vec<u8>,
    /// Every square's number.
    pub solution: Vec<u8>,
}

/// With `corners`, the path runs from the top left to the bottom right.
pub fn generate(w: usize, h: usize, corners: bool, rng: &mut Rng) -> Puzzle {
    let n = w * h;
    loop {
        let (head, tail) = if corners { (0, n - 1) } else { (rng.below(n), rng.below(n)) };
        if head == tail {
            continue;
        }
        let Some((grid, solution)) = fill(w, h, head, tail, rng) else { continue };
        if let Some(givens) = strip(&grid, &solution, rng) {
            return Puzzle { grid, givens, solution };
        }
    }
}

/// Lay a path from both ends towards the middle. `None` if it gets stuck.
fn fill(w: usize, h: usize, mut head: usize, mut tail: usize, rng: &mut Rng) -> Option<(Grid, Vec<u8>)> {
    let n = w * h;
    let mut grid = Grid { w, h, dirs: vec![0; n] };
    let mut numbers = vec![0; n];
    numbers[head] = 1;
    numbers[tail] = n as u8;
    let mut filled = 2;

    let open = |grid: &Grid, numbers: &[u8], cell: usize| -> Vec<(usize, u8)> {
        (0..8).flat_map(|d| grid.ray(cell, d).map(move |c| (c, d))).filter(|&(c, _)| numbers[c] == 0).collect()
    };
    while filled < n {
        // Extend each end in turn, and keep going while there's only one way.
        for from_head in [true, false] {
            let mut options = open(&grid, &numbers, if from_head { head } else { tail });
            loop {
                if options.is_empty() {
                    // Filling the last square also ends up here.
                    if filled == n {
                        break;
                    }
                    return None;
                }
                let (cell, dir) = options[rng.below(options.len())];
                if from_head {
                    grid.dirs[head] = dir;
                    numbers[cell] = numbers[head] + 1;
                    head = cell;
                } else {
                    grid.dirs[cell] = (dir + 4) % 8;
                    numbers[cell] = numbers[tail] - 1;
                    tail = cell;
                }
                filled += 1;
                options = open(&grid, &numbers, cell);
                if options.len() != 1 {
                    break;
                }
            }
        }
    }
    // The two ends have to line up.
    grid.dirs[head] = (0..8).find(|&d| grid.ray(head, d).any(|c| c == tail))?;
    Some((grid, numbers))
}

/// Choose which numbers to print. `None` if even all of them aren't enough.
fn strip(grid: &Grid, solution: &[u8], rng: &mut Rng) -> Option<Vec<u8>> {
    let n = grid.len();
    let is_end = |c: usize| solution[c] == 1 || solution[c] as usize == n;
    let solves = |givens: &[u8], next: &mut [u8]| solve(grid, givens, next).expect("the path itself is a solution");

    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        order.swap(i, rng.below(i + 1));
    }

    // Add numbers, each where the solver doesn't know it yet, until it finishes.
    let mut givens: Vec<u8> = (0..n).map(|c| if is_end(c) { solution[c] } else { 0 }).collect();
    let mut next = vec![NONE; n];
    let mut done = solves(&givens, &mut next);
    for &c in &order {
        if done {
            break;
        }
        if Position::new(grid, &givens, &next).is_some_and(|p| p.numbers[c] == 0) {
            givens[c] = solution[c];
            done = solves(&givens, &mut next);
        }
    }
    if !done {
        return None;
    }

    // Then take away any that turn out not to be needed.
    for &c in order.iter().filter(|&&c| !is_end(c)) {
        let given = std::mem::take(&mut givens[c]);
        if given != 0 && !solves(&givens, &mut vec![NONE; n]) {
            givens[c] = given;
        }
    }
    Some(givens)
}
