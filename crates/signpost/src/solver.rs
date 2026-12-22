//! Signpost solver, ported from Simon Tatham's `signpost.c` (`solve_single`,
//! `isvalidmove`, and `move_couldfit`). Used by the generator to guarantee
//! puzzles that logic can finish, and by the game for its rules and hints.
//!
//! Unlike the original it makes one link at a time, so each can be explained.
//!
//! Original C code: Copyright (c) 2004-2024 Simon Tatham and contributors,
//! MIT license (see THIRD_PARTY_LICENSE-puzzles.txt).
//! Rust port: Copyright (c) 2026 We Deftly LLC, MIT license (see LICENSE).

use crate::grid::{Grid, NONE};

/// Some links on a board, and the chains and numbers that follow from them.
pub struct Position<'a> {
    grid: &'a Grid,
    pub next: Vec<u8>,
    pub prev: Vec<u8>,
    /// Each chain's squares in order. A square on its own is a chain of one.
    pub chains: Vec<Vec<usize>>,
    /// Which chain each square is in.
    pub chain: Vec<usize>,
    /// 0 where the number isn't known.
    pub numbers: Vec<u8>,
    /// The square holding each number, or `NONE`. Index 0 is unused.
    at: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Reason {
    /// The two squares already hold consecutive numbers.
    Consecutive = 0,
    /// `from` has only one square it can lead to.
    OneWayOut = 1,
    /// `to` has only one square that can lead to it.
    OneWayIn = 2,
}

/// A link that has to be there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub from: usize,
    pub to: usize,
    pub reason: Reason,
    /// Squares that would be possible too, if the numbers had room.
    pub crowded: Vec<usize>,
}

/// The links made so far can't all be right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contradiction;

impl<'a> Position<'a> {
    /// `None` if the links break the rules: one off its arrow, two into one
    /// square, a loop, or numbers that clash or run off either end.
    pub fn new(grid: &'a Grid, givens: &[u8], next: &[u8]) -> Option<Self> {
        let n = grid.len();
        let mut prev = vec![NONE; n];
        for (from, &to) in next.iter().enumerate().filter(|&(_, &to)| to != NONE) {
            if to as usize >= n || prev[to as usize] != NONE || !grid.points(from, to as usize) {
                return None;
            }
            prev[to as usize] = from as u8;
        }

        let mut chains = Vec::new();
        let mut chain = vec![usize::MAX; n];
        let mut numbers = vec![0; n];
        let mut at = vec![NONE; n + 1];
        for head in (0..n).filter(|&c| prev[c] == NONE) {
            let follow = |&c: &usize| Some(next[c]).filter(|&to| to != NONE).map(usize::from);
            let cells: Vec<usize> = std::iter::successors(Some(head), follow).collect();
            let mut first = None;
            for (k, &c) in cells.iter().enumerate() {
                chain[c] = chains.len();
                if givens[c] != 0 {
                    let start = (givens[c] as usize).checked_sub(k)?;
                    if start == 0 || first.is_some_and(|f| f != start) {
                        return None;
                    }
                    first = Some(start);
                }
            }
            if let Some(first) = first {
                for (k, &c) in cells.iter().enumerate() {
                    if first + k > n || at[first + k] != NONE {
                        return None;
                    }
                    at[first + k] = c as u8;
                    numbers[c] = (first + k) as u8;
                }
            }
            chains.push(cells);
        }
        // Whatever no chain's head leads to goes round in a loop.
        if chain.contains(&usize::MAX) {
            return None;
        }
        Some(Position { grid, next: next.to_vec(), prev, chains, chain, numbers, at })
    }

    /// Where a number is, if it's known.
    pub fn find(&self, number: usize) -> Option<usize> {
        self.at.get(number).filter(|&&c| c != NONE).map(|&c| c as usize)
    }

    /// Whether the rules allow this link, leaving aside whether the numbers
    /// have room for it.
    pub fn allows(&self, from: usize, to: usize) -> bool {
        let (a, b) = (self.numbers[from], self.numbers[to]);
        self.next[from] == NONE
            && self.prev[to] == NONE
            && self.chain[from] != self.chain[to]
            && a as usize != self.grid.len()
            && b != 1
            && (a == 0 || b == 0 || a + 1 == b)
            && self.grid.points(from, to)
    }

    /// Whether the numbers have room for a link that `allows` accepts.
    pub fn fits(&self, from: usize, to: usize) -> bool {
        let missing = |k: &usize| self.at[*k] == NONE;
        let len = |c: usize| self.chains[self.chain[c]].len();
        match (self.numbers[from] as usize, self.numbers[to] as usize) {
            (0, 0) => true,
            (a, 0) => (a + 1..=self.grid.len()).take_while(missing).count() >= len(to),
            (0, b) => (1..b).rev().take_while(missing).count() >= len(from),
            (a, b) => a + 1 == b,
        }
    }

    /// Squares that `from` could lead to.
    pub fn targets(&self, from: usize) -> Vec<usize> {
        self.grid.ahead(from).filter(|&to| self.allows(from, to)).collect()
    }

    /// Squares that could lead to `to`.
    pub fn sources(&self, to: usize) -> Vec<usize> {
        (0..self.grid.len()).filter(|&from| self.allows(from, to)).collect()
    }

    /// The easiest link that must be there, `None` if nothing is certain.
    pub fn step(&self) -> Result<Option<Step>, Contradiction> {
        let n = self.grid.len();
        // Links that need no counting come first.
        let mut counted = None;
        let mut consider = |cell: usize, reason: Reason| {
            let options = match reason {
                Reason::OneWayIn => self.sources(cell),
                _ => self.targets(cell),
            };
            let ends = |other: usize| if reason == Reason::OneWayIn { (other, cell) } else { (cell, other) };
            let (roomy, crowded): (Vec<_>, Vec<_>) = options.into_iter().partition(|&o| {
                let (from, to) = ends(o);
                self.fits(from, to)
            });
            let &[only] = roomy.as_slice() else {
                return if roomy.is_empty() { Err(Contradiction) } else { Ok(None) };
            };
            let (from, to) = ends(only);
            let both = self.numbers[from] != 0 && self.numbers[to] != 0;
            let step = Step { from, to, reason: if both { Reason::Consecutive } else { reason }, crowded };
            if both || step.crowded.is_empty() {
                return Ok(Some(step));
            }
            counted.get_or_insert(step);
            Ok(None)
        };
        let mut found = None;
        for c in (0..n).filter(|&c| self.next[c] == NONE && self.numbers[c] as usize != n) {
            found = found.or(consider(c, Reason::OneWayOut)?);
        }
        for c in (0..n).filter(|&c| self.prev[c] == NONE && self.numbers[c] != 1) {
            found = found.or(consider(c, Reason::OneWayIn)?);
        }
        Ok(found.or(counted))
    }

    /// One chain that takes in every square.
    pub fn solved(&self) -> bool {
        self.chains.len() == 1
    }
}

/// Make every link that has to be there. Returns whether that finishes it.
pub fn solve(grid: &Grid, givens: &[u8], next: &mut [u8]) -> Result<bool, Contradiction> {
    loop {
        let position = Position::new(grid, givens, next).ok_or(Contradiction)?;
        match position.step()? {
            Some(step) => next[step.from] = step.to as u8,
            None => return Ok(position.solved()),
        }
    }
}
