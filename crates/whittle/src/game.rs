//! Playable game state: marks, unlimited undo and redo, checking, and hints.
//! Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::grid::{Grid, Op, KEEP, OPEN, OUT, SIZES};
use crate::solver::{Level, Solver, Step};
use dally_rng::Rng;

/// The first version had no operation, since every grid was for adding.
const SAVE_VERSION: u8 = 2;

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    marks: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

impl Game {
    /// `top` is the highest number. `None` if it or the size is out of range.
    pub fn new(op: Op, size: usize, top: usize, level: Level, seed: u64) -> Option<Self> {
        if !SIZES.contains(&size) || !op.tops().contains(&top) {
            return None;
        }
        let puzzle = generate(op, size, top, level, &mut Rng::new(seed));
        let marks = vec![OPEN; size * size];
        Some(Game { puzzle, marks, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn grid(&self) -> &Grid {
        &self.puzzle.grid
    }
    /// `OPEN`, `OUT`, or `KEEP` for every square.
    pub fn marks(&self) -> &[u8] {
        &self.marks
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// Every total is met. Marking what stays is only for the player.
    pub fn solved(&self) -> bool {
        self.marks.iter().zip(&self.puzzle.solution).all(|(&m, &s)| (m == OUT) == (s == OUT))
    }

    /// Switch to new marks as one undoable move. Returns whether they differed.
    fn commit(&mut self, marks: Vec<u8>) -> bool {
        if marks == self.marks {
            return false;
        }
        self.undo.push(std::mem::replace(&mut self.marks, marks));
        self.redo.clear();
        true
    }

    /// Give every square listed this mark, or clear them with `OPEN`, as one move.
    pub fn mark(&mut self, cells: &[usize], mark: u8) -> bool {
        if mark > KEEP || self.solved() {
            return false;
        }
        let mut marks = self.marks.clone();
        for &c in cells {
            if let Some(m) = marks.get_mut(c) {
                *m = mark;
            }
        }
        self.commit(marks)
    }

    /// `mark` in place of the last move, as when a square is tapped through its
    /// marks. Undo then goes back to before the first of them. If the last move
    /// changed any other square, it stays, and this is a move of its own.
    pub fn remark(&mut self, cells: &[usize], mark: u8) -> bool {
        if self.solved() {
            return false;
        }
        let same = |marks: &Vec<u8>| differences(marks, &self.marks).iter().all(|c| cells.contains(c));
        if let Some(marks) = self.undo.pop_if(|marks| same(marks)) {
            self.marks = marks;
            self.redo.clear();
        }
        self.mark(cells, mark)
    }

    /// Clear every square that `mistakes` lists.
    pub fn clear_mistakes(&mut self) -> bool {
        self.mark(&self.mistakes(), OPEN)
    }

    /// Back to no marks. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(vec![OPEN; self.marks.len()])
    }

    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(marks) = self.undo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.marks, marks);
        let changed = differences(&old, &self.marks);
        self.redo.push(old);
        changed
    }

    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(marks) = self.redo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.marks, marks);
        let changed = differences(&old, &self.marks);
        self.undo.push(old);
        changed
    }

    /// What each line makes, without the numbers crossed out.
    pub fn current(&self) -> Vec<u32> {
        (0..self.grid().totals.len()).map(|l| self.grid().remaining(&self.marks, l)).collect()
    }

    /// Lines with so much crossed out that what's left is under their total.
    /// Marking what stays never counts, and nor does a missing factor: the
    /// player can't see those at a glance, so they're for `mistakes`.
    pub fn clashes(&self) -> Vec<usize> {
        let totals = &self.grid().totals;
        self.current().iter().zip(totals).enumerate().filter(|(_, (made, total))| made < total).map(|(l, _)| l).collect()
    }

    /// Squares marked the other way in the solution.
    pub fn mistakes(&self) -> Vec<usize> {
        let s = &self.puzzle.solution;
        (0..s.len()).filter(|&c| self.marks[c] != OPEN && self.marks[c] != s[c]).collect()
    }

    /// The easiest next step. `None` when solved, or while a square is wrong,
    /// since nothing sound follows from a mistake.
    pub fn hint(&self) -> Option<Step> {
        if self.solved() || !self.mistakes().is_empty() {
            return None;
        }
        Solver::new(self.grid()).next(&self.marks)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let Puzzle { grid, top, solution, .. } = &self.puzzle;
        let mut out = vec![SAVE_VERSION, grid.op as u8, grid.size as u8, *top as u8];
        for part in [&grid.numbers, solution, &self.marks] {
            out.extend(part);
        }
        for moves in [&self.undo, &self.redo] {
            out.extend((moves.len() as u32).to_le_bytes());
            out.extend(moves.iter().flatten());
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let op = match r.take(1)? {
            [1] => Op::Add,
            [SAVE_VERSION] => Op::from_u8(r.take(1)?[0])?,
            _ => return None,
        };
        let &[size, top] = r.take(2)? else { return None };
        let (size, top) = (size as usize, top as usize);
        if !SIZES.contains(&size) || !op.tops().contains(&top) {
            return None;
        }
        let squares = size * size;
        let numbers = r.take(squares)?.to_vec();
        let solution = r.marks(squares)?;
        if numbers.iter().any(|&n| !(op.lowest()..=top).contains(&(n as usize))) || solution.contains(&OPEN) {
            return None;
        }
        // The totals and level follow from the rest, so they aren't saved.
        let grid = Grid::new(op, size, numbers, &solution);
        let level = Solver::new(&grid).level()?;
        let marks = r.marks(squares)?;
        let undo = r.moves(squares)?;
        let redo = r.moves(squares)?;
        r.0.is_empty().then_some(Game { puzzle: Puzzle { grid, top, level, solution }, marks, undo, redo })
    }
}

fn differences(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len()).filter(|&c| a[c] != b[c]).collect()
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn marks(&mut self, squares: usize) -> Option<Vec<u8>> {
        let marks = self.take(squares)?;
        marks.iter().all(|&m| m <= KEEP).then(|| marks.to_vec())
    }
    fn moves(&mut self, squares: usize) -> Option<Vec<Vec<u8>>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.marks(squares)).collect()
    }
}
