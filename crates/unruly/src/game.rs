//! Playable game state: colors, unlimited undo and redo, checking, and hints.
//! Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::rules::{Rules, EMPTY};
use crate::solver::{Level, Solver, Step};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub step: Step,
    /// The filled squares it follows from.
    pub support: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    board: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

impl Game {
    pub fn new(rules: Rules, level: Level, seed: u64) -> Self {
        let puzzle = generate(&rules, level, &mut Rng::new(seed));
        let board = puzzle.givens.clone();
        Game { puzzle, board, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn rules(&self) -> &Rules {
        &self.puzzle.rules
    }
    /// Every square's color, 0 for empty.
    pub fn board(&self) -> &[u8] {
        &self.board
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn solved(&self) -> bool {
        self.board == self.puzzle.solution
    }

    /// Switch to a new board as one undoable move. Returns whether it differed.
    fn commit(&mut self, board: Vec<u8>) -> bool {
        if board == self.board {
            return false;
        }
        self.undo.push(std::mem::replace(&mut self.board, board));
        self.redo.clear();
        true
    }

    /// Give every square listed this color, or empty them with 0, as one move.
    /// Given squares stay as they are.
    pub fn fill(&mut self, cells: &[usize], color: u8) -> bool {
        if color as usize > self.rules().colors || self.solved() {
            return false;
        }
        let mut board = self.board.clone();
        for &c in cells {
            if self.puzzle.givens.get(c) == Some(&EMPTY) {
                board[c] = color;
            }
        }
        self.commit(board)
    }

    /// `fill` in place of the last move, as when a square is tapped through its
    /// colors. Undo then goes back to before the first of them. If the last move
    /// changed any other square, it stays, and this is a move of its own.
    pub fn refill(&mut self, cells: &[usize], color: u8) -> bool {
        if self.solved() {
            return false;
        }
        let same = |board: &Vec<u8>| differences(board, &self.board).iter().all(|c| cells.contains(c));
        if let Some(board) = self.undo.pop_if(|board| same(board)) {
            self.board = board;
            self.redo.clear();
        }
        self.fill(cells, color)
    }

    /// Empty every square that `mistakes` lists.
    pub fn clear_mistakes(&mut self) -> bool {
        self.fill(&self.mistakes(), EMPTY)
    }

    /// Back to the given squares. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(self.puzzle.givens.clone())
    }

    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(board) = self.undo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.board, board);
        let changed = differences(&old, &self.board);
        self.redo.push(old);
        changed
    }

    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(board) = self.redo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.board, board);
        let changed = differences(&old, &self.board);
        self.undo.push(old);
        changed
    }

    /// Squares that break a rule together: too many side by side, too many in a
    /// line, or two lines the same.
    pub fn clashes(&self) -> Vec<usize> {
        let rules = self.rules();
        let twins = rules.twins(&self.board).into_iter().flat_map(|(a, b)| [a, b]).flat_map(|l| rules.line(l));
        let mut out = rules.extras(&self.board);
        out.extend(rules.runs(&self.board).into_iter().flatten().chain(twins));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Squares whose color isn't the solution's.
    pub fn mistakes(&self) -> Vec<usize> {
        let s = &self.puzzle.solution;
        (0..s.len()).filter(|&c| self.board[c] != EMPTY && self.board[c] != s[c]).collect()
    }

    /// The easiest next square. `None` when solved, or while a square is wrong,
    /// since nothing sound follows from a mistake.
    pub fn hint(&self) -> Option<Hint> {
        if !self.mistakes().is_empty() {
            return None;
        }
        let solver = Solver::new(self.rules());
        let step = solver.next(&self.board)?;
        Some(Hint { step, support: solver.support(&self.board, &step) })
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let Puzzle { rules, givens, solution, .. } = &self.puzzle;
        let mut out = vec![SAVE_VERSION, rules.w as u8, rules.h as u8, rules.colors as u8, rules.unique as u8];
        for part in [givens, solution, &self.board] {
            out.extend(part);
        }
        for boards in [&self.undo, &self.redo] {
            out.extend((boards.len() as u32).to_le_bytes());
            out.extend(boards.iter().flatten());
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[SAVE_VERSION, w, h, colors, unique @ 0..=1] = r.take(5)? else { return None };
        let rules = Rules::new(w as usize, h as usize, colors as usize, unique == 1)?;
        let givens = r.take(rules.len())?.to_vec();
        let solution = r.board(&rules, &givens)?;
        if solution.contains(&EMPTY) || !rules.follows(&solution) {
            return None;
        }
        // The level follows from the puzzle, so it isn't saved.
        let level = Solver::new(&rules).level(&givens)?;
        let board = r.board(&rules, &givens)?;
        let undo = r.boards(&rules, &givens)?;
        let redo = r.boards(&rules, &givens)?;
        r.0.is_empty().then_some(Game { puzzle: Puzzle { rules, level, givens, solution }, board, undo, redo })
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
    /// A board with real colors that keeps every given square.
    fn board(&mut self, rules: &Rules, givens: &[u8]) -> Option<Vec<u8>> {
        let board = self.take(rules.len())?;
        let ok = board.iter().zip(givens).all(|(&b, &g)| b as usize <= rules.colors && (g == EMPTY || b == g));
        ok.then(|| board.to_vec())
    }
    fn boards(&mut self, rules: &Rules, givens: &[u8]) -> Option<Vec<Vec<u8>>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.board(rules, givens)).collect()
    }
}
