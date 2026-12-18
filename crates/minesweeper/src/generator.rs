//! Board generator, ported from Simon Tatham's `mines.c` (`minegen` and
//! `mineperturb`). Places mines at random away from the first click, then
//! runs the solver; whenever the solver gets stuck, mines are shuffled out of
//! (or into) the region it's stuck on until the board is solvable from the
//! first click without guessing.
//!
//! Original C code: Copyright (c) 2004-2024 Simon Tatham and contributors,
//! MIT licence (see THIRD_PARTY_LICENCE-puzzles.txt).
//! Rust port: Copyright (c) 2026 We Deftly LLC, MIT licence (see LICENSE).

use crate::grid::Grid;
use crate::rng::Rng;
use crate::solver::{self, Oracle, MINE, UNKNOWN};

struct MineCtx<'a> {
    grid: &'a Grid,
    mines: &'a mut [bool],
    opened: Vec<bool>,
    start: usize,
    allow_big_perturbs: bool,
    perturbs_since_last_open: usize,
    rng: &'a mut Rng,
}

impl MineCtx<'_> {
    fn count(&self, tile: usize) -> i8 {
        self.grid.neighbours(tile).iter().filter(|&&n| self.mines[n]).count() as i8
    }
}

impl Oracle for MineCtx<'_> {
    fn open(&mut self, tile: usize) -> i8 {
        if self.mines[tile] {
            return MINE; // *bang*
        }
        if !self.opened[tile] {
            self.opened[tile] = true;
            self.perturbs_since_last_open = 0;
        }
        self.count(tile)
    }

    fn can_perturb(&self) -> bool {
        true
    }

    fn random_below(&mut self, n: usize) -> usize {
        self.rng.below(n)
    }

    /// Normally passed a set; `None` means "the entire unknown area".
    /// Perturbing the whole unknown area makes every density workable, but
    /// produces dull boards (mines packed into corners), so it is only
    /// allowed after many failed attempts.
    fn perturb(&mut self, board: &mut [i8], set: Option<&[usize]>) -> Option<Vec<(usize, i32)>> {
        if set.is_none() && !self.allow_big_perturbs {
            return None;
        }

        self.perturbs_since_last_open += 1;
        if self.perturbs_since_last_open >= self.grid.width || self.perturbs_since_last_open >= self.grid.height {
            return None; // too many perturbs without opening a new square
        }

        let ntiles = self.grid.len();
        let in_set = |tile: usize, board: &[i8]| match set {
            None => board[tile] == UNKNOWN,
            Some(s) => s.contains(&tile),
        };

        // Candidate squares in preference order: unknown squares bordering
        // known space, then other unknown squares, then (last resort) known
        // squares, never near the start. Each class is shuffled.
        let mut sqlist: Vec<(u8, u32, usize)> = Vec::with_capacity(ntiles);
        for tile in 0..ntiles {
            if tile == self.start || self.grid.is_neighbour(tile, self.start) || in_set(tile, board) {
                continue;
            }
            let class = if board[tile] != UNKNOWN {
                3
            } else if self.grid.neighbours(tile).iter().any(|&n| board[n] != UNKNOWN) {
                1
            } else {
                2
            };
            sqlist.push((class, self.rng.bits31(), tile));
        }
        sqlist.sort_unstable();

        let set_tiles: Vec<usize> = match set {
            Some(s) => s.to_vec(),
            None => (0..ntiles).filter(|&t| board[t] == UNKNOWN).collect(),
        };
        let nfull = set_tiles.iter().filter(|&&t| self.mines[t]).count();
        let nempty = set_tiles.len() - nfull;

        // Walk the candidates until we find either `nfull` empty squares
        // (to swap the set's mines into) or `nempty` full squares (to fill
        // the set from).
        let mut tofill = Vec::new();
        let mut toempty = Vec::new();
        for &(_, _, tile) in &sqlist {
            if self.mines[tile] {
                toempty.push(tile);
            } else {
                tofill.push(tile);
            }
            if tofill.len() == nfull || toempty.len() == nempty {
                break;
            }
        }

        // Not enough of either: settle for partially filling the set (this
        // happens at high densities, where mines must pack around the edges).
        let mut setlist: Option<Vec<usize>> = None;
        if tofill.len() != nfull && toempty.len() != nempty {
            debug_assert!(!toempty.is_empty());
            let mut list: Vec<usize> = set_tiles.iter().copied().filter(|&t| !self.mines[t]).collect();
            debug_assert!(list.len() > toempty.len());
            for k in 0..toempty.len() {
                let index = k + self.rng.below(list.len() - k);
                list.swap(k, index);
            }
            list.truncate(toempty.len());
            setlist = Some(list);
        }

        let (todo, dtodo, dset) = if setlist.is_none() && tofill.len() == nfull {
            (tofill, 1, -1)
        } else {
            (toempty, -1, 1)
        };

        let mut changes: Vec<(usize, i32)> = todo.iter().map(|&t| (t, dtodo)).collect();
        match setlist {
            Some(list) => changes.extend(list.into_iter().map(|t| (t, dset))),
            None => {
                for &t in &set_tiles {
                    let currval = if self.mines[t] { 1 } else { -1 };
                    if dset == -currval {
                        changes.push((t, dset));
                    }
                }
            }
        }

        if changes.is_empty() {
            return None;
        }

        // Apply the changes, keeping any numbers already on the board right.
        for &(tile, delta) in &changes {
            debug_assert!((delta < 0) ^ !self.mines[tile]);
            self.mines[tile] = delta > 0;
            for &n in self.grid.neighbours(tile) {
                if board[n] >= 0 {
                    board[n] += delta as i8;
                }
            }
            if board[tile] != UNKNOWN {
                board[tile] = if delta > 0 { MINE } else { self.count(tile) };
            }
        }

        Some(changes)
    }
}

/// Generate a mine layout of `nmines` mines for which `start` (and its
/// neighbours) are clear. If `unique` is set the board is guaranteed to be
/// solvable from `start` by pure deduction.
pub fn generate(grid: &Grid, nmines: usize, start: usize, unique: bool, rng: &mut Rng) -> Vec<bool> {
    let ntiles = grid.len();
    let mut mines = vec![false; ntiles];
    let mut ntries = 0u32;

    loop {
        ntries += 1;
        mines.iter_mut().for_each(|m| *m = false);

        // Place n mines (or as many as fit), none at or next to `start`.
        let mut candidates: Vec<usize> =
            (0..ntiles).filter(|&t| t != start && !grid.is_neighbour(t, start)).collect();
        let n = nmines.min(candidates.len());
        for _ in 0..n {
            let i = rng.below(candidates.len());
            mines[candidates.swap_remove(i)] = true;
        }

        if !unique {
            return mines;
        }

        let mut ctx = MineCtx {
            grid,
            mines: &mut mines,
            opened: vec![false; ntiles],
            start,
            allow_big_perturbs: ntries > 100,
            perturbs_since_last_open: 0,
            rng: &mut *rng,
        };

        // Run the solver repeatedly; each run may perturb the layout. Stop
        // when a run succeeds with no perturbation at all, or gives up.
        // (Tatham's `prevret` check is retained but, as in the original, is
        // never armed; termination comes from the perturb limit.)
        let prevret = -2;
        let success = loop {
            let mut board = vec![UNKNOWN; ntiles];
            board[start] = ctx.open(start);
            debug_assert_eq!(board[start], 0);
            let ret = solver::solve(grid, Some(n as i32), &mut board, &mut ctx);
            if ret < 0 || (prevret >= 0 && ret >= prevret) {
                break false;
            } else if ret == 0 {
                break true;
            }
        };

        if success {
            return mines;
        }
    }
}
