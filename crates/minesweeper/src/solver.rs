//! Minesweeper solver, ported from Simon Tatham's `mines.c` (`minesolve` and
//! its set store). Used by the generator to guarantee boards that can be
//! solved without guessing, and by the game to give honest hints.
//!
//! Original C code: Copyright (c) 2004-2024 Simon Tatham and contributors,
//! MIT licence (see THIRD_PARTY_LICENCE-puzzles.txt).
//! Rust port: Copyright (c) 2026 We Deftly LLC, MIT licence (see LICENSE).

use crate::grid::Grid;
use std::collections::VecDeque;

/// Board value for a square whose contents are not known.
pub const UNKNOWN: i8 = -2;
/// Board value for a square known to be a mine.
pub const MINE: i8 = -1;

/// The solver's view of the outside world: it may open squares it has proven
/// safe, and (when generating) ask for the layout to be perturbed when stuck.
pub trait Oracle {
    /// Open a square the solver has deduced is safe; returns its number.
    fn open(&mut self, tile: usize) -> i8;

    /// Whether `perturb` is available. Pure solving returns false.
    fn can_perturb(&self) -> bool {
        false
    }

    /// Uniform random integer in `0..n`, used to pick a set to perturb.
    fn random_below(&mut self, _n: usize) -> usize {
        0
    }

    /// Fill or empty `set` (or, if `None`, the entire unknown area) by moving
    /// mines elsewhere. Returns the changes as `(tile, +1 | -1)`.
    fn perturb(&mut self, _board: &mut [i8], _set: Option<&[usize]>) -> Option<Vec<(usize, i32)>> {
        None
    }
}

/* ----------------------------------------------------------------------
 * Sets and todo list.
 *
 * A number of small localised sets, each with a mine count, are kept in
 * an ordered "all" list; some of them are also linked into a to-do list.
 * Order matters (it drives which set gets perturbed), so we keep Tatham's
 * doubly-linked lists, using indices into an arena.
 */

#[derive(Clone, Debug)]
struct Set {
    tiles: Vec<usize>, // always sorted
    mines: i32,
    todo: bool,
    todo_prev: Option<usize>,
    todo_next: Option<usize>,
    all_prev: Option<usize>,
    all_next: Option<usize>,
}

#[derive(Default)]
struct SetStore {
    arena: Vec<Option<Set>>,
    free: Vec<usize>,
    n: usize,
    all_head: Option<usize>,
    all_tail: Option<usize>,
    todo_head: Option<usize>,
    todo_tail: Option<usize>,
}

impl SetStore {
    fn get(&self, id: usize) -> &Set {
        self.arena[id].as_ref().expect("live set")
    }

    fn get_mut(&mut self, id: usize) -> &mut Set {
        self.arena[id].as_mut().expect("live set")
    }

    fn all_ids(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.n);
        let mut cur = self.all_head;
        while let Some(id) = cur {
            out.push(id);
            cur = self.get(id).all_next;
        }
        out
    }

    fn add_todo(&mut self, id: usize) {
        if self.get(id).todo {
            return;
        }
        let tail = self.todo_tail;
        {
            let s = self.get_mut(id);
            s.todo_prev = tail;
            s.todo_next = None;
            s.todo = true;
        }
        match tail {
            Some(t) => self.get_mut(t).todo_next = Some(id),
            None => self.todo_head = Some(id),
        }
        self.todo_tail = Some(id);
    }

    fn find_equal(&self, tiles: &[usize], except: Option<usize>) -> bool {
        let mut cur = self.all_head;
        while let Some(id) = cur {
            let s = self.get(id);
            if Some(id) != except && s.tiles == tiles {
                return true;
            }
            cur = s.all_next;
        }
        false
    }

    /// Add a set to the store (unless an identical one exists) and queue it.
    fn add(&mut self, mut tiles: Vec<usize>, mines: i32) {
        tiles.sort_unstable();
        if self.find_equal(&tiles, None) {
            return;
        }
        let set = Set {
            tiles,
            mines,
            todo: false,
            todo_prev: None,
            todo_next: None,
            all_prev: self.all_tail,
            all_next: None,
        };
        let id = match self.free.pop() {
            Some(id) => {
                self.arena[id] = Some(set);
                id
            }
            None => {
                self.arena.push(Some(set));
                self.arena.len() - 1
            }
        };
        match self.all_tail {
            Some(t) => self.get_mut(t).all_next = Some(id),
            None => self.all_head = Some(id),
        }
        self.all_tail = Some(id);
        self.n += 1;
        self.add_todo(id);
    }

    fn unlink_todo(&mut self, id: usize) {
        let (prev, next, on) = {
            let s = self.get(id);
            (s.todo_prev, s.todo_next, s.todo)
        };
        if !on {
            return;
        }
        match prev {
            Some(p) => self.get_mut(p).todo_next = next,
            None => self.todo_head = next,
        }
        match next {
            Some(nx) => self.get_mut(nx).todo_prev = prev,
            None => self.todo_tail = prev,
        }
        let s = self.get_mut(id);
        s.todo = false;
        s.todo_prev = None;
        s.todo_next = None;
    }

    fn remove(&mut self, id: usize) {
        self.unlink_todo(id);
        let (prev, next) = {
            let s = self.get(id);
            (s.all_prev, s.all_next)
        };
        match prev {
            Some(p) => self.get_mut(p).all_next = next,
            None => self.all_head = next,
        }
        match next {
            Some(nx) => self.get_mut(nx).all_prev = prev,
            None => self.all_tail = prev,
        }
        self.n -= 1;
        self.arena[id] = None;
        self.free.push(id);
    }

    /// If set `id` duplicates another set, remove it; otherwise queue it.
    fn check_uniq(&mut self, id: usize) {
        let tiles = self.get(id).tiles.clone();
        if self.find_equal(&tiles, Some(id)) {
            self.remove(id);
        } else {
            self.add_todo(id);
        }
    }

    fn containing(&self, tile: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut cur = self.all_head;
        while let Some(id) = cur {
            let s = self.get(id);
            if s.tiles.binary_search(&tile).is_ok() {
                out.push(id);
            }
            cur = s.all_next;
        }
        out
    }

    fn overlapping(&self, tiles: &[usize]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut cur = self.all_head;
        while let Some(id) = cur {
            let s = self.get(id);
            if sorted_overlap(tiles, &s.tiles) {
                out.push(id);
            }
            cur = s.all_next;
        }
        out
    }

    fn pop_todo(&mut self) -> Option<usize> {
        let id = self.todo_head?;
        self.unlink_todo(id);
        Some(id)
    }
}

fn sorted_overlap(a: &[usize], b: &[usize]) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => return true,
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    false
}

/// The "wings" of two sorted sets: (a - b, b - a).
fn wings(a: &[usize], b: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let (mut w1, mut w2) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => {
                w1.push(a[i]);
                i += 1;
            }
            std::cmp::Ordering::Greater => {
                w2.push(b[j]);
                j += 1;
            }
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
        }
    }
    w1.extend_from_slice(&a[i..]);
    w2.extend_from_slice(&b[j..]);
    (w1, w2)
}

/// Queue of squares whose contents have just become known.
struct SquareTodo {
    queue: VecDeque<usize>,
    queued: Vec<bool>,
}

impl SquareTodo {
    fn push(&mut self, tile: usize) {
        if !self.queued[tile] {
            self.queued[tile] = true;
            self.queue.push_back(tile);
        }
    }

    fn pop(&mut self) -> Option<usize> {
        let t = self.queue.pop_front()?;
        self.queued[t] = false;
        Some(t)
    }
}

fn known_squares<O: Oracle>(
    todo: &mut SquareTodo,
    board: &mut [i8],
    oracle: &mut O,
    tiles: &[usize],
    mine: bool,
) {
    for &tile in tiles {
        // It's possible the square is already known; don't add it twice.
        if board[tile] == UNKNOWN {
            if mine {
                board[tile] = MINE; // and don't open it!
            } else {
                board[tile] = oracle.open(tile);
                debug_assert!(board[tile] != MINE, "*bang*");
            }
            todo.push(tile);
        }
    }
}

/// Main solver entry point.
///
/// `board` holds existing knowledge: `MINE` for a known mine, `0..=8` for an
/// opened square, `UNKNOWN` otherwise. `total_mines` enables global
/// deductions from the overall mine count. The board is filled in as far as
/// deduction allows.
///
/// Returns -1 if deduction stalled, 0 if it fully succeeded, or the number of
/// perturbations that were needed along the way.
pub fn solve<O: Oracle>(grid: &Grid, total_mines: Option<i32>, board: &mut [i8], oracle: &mut O) -> i32 {
    let ntiles = grid.len();
    let mut ss = SetStore::default();
    let mut todo = SquareTodo { queue: VecDeque::new(), queued: vec![false; ntiles] };
    let mut nperturbs = 0;

    for (i, &v) in board.iter().enumerate() {
        if v != UNKNOWN {
            todo.push(i);
        }
    }

    loop {
        let mut done_something = false;

        // Process newly known squares: build a set around each opened one,
        // and strike the square out of any set containing it.
        while let Some(tile) = todo.pop() {
            if board[tile] >= 0 {
                let mut mines = board[tile] as i32;
                let mut tiles = Vec::new();
                for &ni in grid.neighbours(tile) {
                    if board[ni] == MINE {
                        mines -= 1;
                    } else if board[ni] == UNKNOWN {
                        tiles.push(ni);
                    }
                }
                if !tiles.is_empty() {
                    ss.add(tiles, mines);
                }
            }

            for id in ss.containing(tile) {
                let s = ss.get_mut(id);
                let pos = s.tiles.binary_search(&tile).expect("tile in set");
                s.tiles.remove(pos);
                if board[tile] == MINE {
                    s.mines -= 1;
                }
                if s.tiles.is_empty() {
                    ss.remove(id);
                } else {
                    ss.check_uniq(id);
                }
            }

            done_something = true;
        }

        if let Some(sid) = ss.pop_todo() {
            let (s_tiles, s_mines) = {
                let s = ss.get(sid);
                (s.tiles.clone(), s.mines)
            };

            // Mine count of zero or of its own cardinality: all known.
            if s_mines == 0 || s_mines == s_tiles.len() as i32 {
                known_squares(&mut todo, board, oracle, &s_tiles, s_mines != 0);
                continue;
            }

            // Otherwise look at every set overlapping this one.
            for s2id in ss.overlapping(&s_tiles) {
                if s2id == sid {
                    continue;
                }
                let (s2_tiles, s2_mines) = {
                    let s2 = ss.get(s2id);
                    (s2.tiles.clone(), s2.mines)
                };
                let (wing1, wing2) = wings(&s_tiles, &s2_tiles);
                let w1_full = wing1.len() as i32 == s_mines - s2_mines;
                let w2_full = wing2.len() as i32 == s2_mines - s_mines;

                // If the extra mines in one set exactly fill its wing, that
                // wing is all mines and the other wing is all clear.
                if w1_full || w2_full {
                    known_squares(&mut todo, board, oracle, &wing1, w1_full);
                    known_squares(&mut todo, board, oracle, &wing2, w2_full);
                    continue;
                }

                // If one set is a subset of the other, the difference is a
                // new set with a known mine count.
                if wing1.is_empty() && !wing2.is_empty() {
                    ss.add(wing2, s2_mines - s_mines);
                } else if wing2.is_empty() && !wing1.is_empty() {
                    ss.add(wing1, s_mines - s2_mines);
                }
            }

            done_something = true;
        } else if let Some(n) = total_mines {
            // All local deductions have failed: try global deduction based
            // on the total mine count.
            let mut minesleft = n;
            let mut squaresleft = 0i32;
            for &v in board.iter() {
                if v == MINE {
                    minesleft -= 1;
                } else if v == UNKNOWN {
                    squaresleft += 1;
                }
            }

            if squaresleft == 0 {
                debug_assert_eq!(minesleft, 0);
                break;
            }

            if minesleft == 0 || minesleft == squaresleft {
                for i in 0..ntiles {
                    if board[i] == UNKNOWN {
                        known_squares(&mut todo, board, oracle, &[i], minesleft != 0);
                    }
                }
                continue;
            }

            // Try every disjoint union of the current sets, looking for one
            // whose complement must be all-mines or all-clear. Capped at ten
            // sets, as in the original, to bound the 2^n search.
            const MAX_SETS: usize = 10;
            let nsets = ss.n;
            if nsets <= MAX_SETS {
                let sets: Vec<(Vec<usize>, i32)> = ss
                    .all_ids()
                    .into_iter()
                    .map(|id| {
                        let s = ss.get(id);
                        (s.tiles.clone(), s.mines)
                    })
                    .collect();
                let mut setused = [false; MAX_SETS];
                let mut cursor: isize = 0;

                loop {
                    if (cursor as usize) < nsets {
                        let c = cursor as usize;
                        let ok = (0..c).all(|i| !setused[i] || !sorted_overlap(&sets[c].0, &sets[i].0));
                        if ok {
                            minesleft -= sets[c].1;
                            squaresleft -= sets[c].0.len() as i32;
                        }
                        setused[c] = ok;
                        cursor += 1;
                    } else {
                        if squaresleft > 0 && (minesleft == 0 || minesleft == squaresleft) {
                            for i in 0..ntiles {
                                if board[i] == UNKNOWN {
                                    let outside = !(0..nsets)
                                        .any(|j| setused[j] && sets[j].0.binary_search(&i).is_ok());
                                    if outside {
                                        known_squares(&mut todo, board, oracle, &[i], minesleft != 0);
                                    }
                                }
                            }
                            done_something = true;
                            break;
                        }

                        // Backtrack to the nearest used set and drop it.
                        cursor -= 1;
                        while cursor >= 0 && !setused[cursor as usize] {
                            cursor -= 1;
                        }
                        if cursor >= 0 {
                            let c = cursor as usize;
                            minesleft += sets[c].1;
                            squaresleft += sets[c].0.len() as i32;
                            setused[c] = false;
                            cursor += 1;
                        } else {
                            break; // exhausted every union; nothing helped
                        }
                    }
                }
            }
        }

        if done_something {
            continue;
        }

        // We're at our wits' end. Ask the oracle to perturb the board.
        if oracle.can_perturb() {
            nperturbs += 1;

            let chosen: Option<Vec<usize>> = if ss.n == 0 {
                None
            } else {
                let i = oracle.random_below(ss.n);
                let id = ss.all_ids()[i];
                Some(ss.get(id).tiles.clone())
            };

            if let Some(changes) = oracle.perturb(board, chosen.as_deref()) {
                // Adjust the mine count of any set overlapping a changed
                // square, and re-queue squares that were known clear.
                for (tile, delta) in changes {
                    if delta < 0 && board[tile] != UNKNOWN {
                        todo.push(tile);
                    }
                    for id in ss.containing(tile) {
                        ss.get_mut(id).mines += delta;
                        ss.add_todo(id);
                    }
                }
                continue;
            }
        }

        break;
    }

    if board.iter().any(|&v| v == UNKNOWN) { -1 } else { nperturbs }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wings_and_overlap() {
        let (a, b) = wings(&[1, 2, 3, 5], &[2, 4, 5, 6]);
        assert_eq!(a, vec![1, 3]);
        assert_eq!(b, vec![4, 6]);
        assert!(sorted_overlap(&[1, 3], &[3, 4]));
        assert!(!sorted_overlap(&[1, 3], &[2, 4]));
    }
}
