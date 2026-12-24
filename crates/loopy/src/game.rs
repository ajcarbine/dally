//! Playable game state: edges, unlimited undo and redo, checking, and hints.
//! Nothing here keeps score.

use crate::generator::{count, generate, Puzzle};
use crate::grid::{Grid, Shape};
use crate::solver::{Clue, Level, Solver, Step, LINE, NONE, OPEN};
use crate::tiling::Kind;
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;
/// Stands for a face without a number.
const BLANK: u8 = 255;

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    board: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

/// What breaks a rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clashes {
    /// Numbers with too many lines, or too few edges left.
    pub faces: Vec<usize>,
    /// Dots where the loop branches or stops short.
    pub dots: Vec<usize>,
    /// Loops that leave something out.
    pub edges: Vec<usize>,
}

impl Game {
    /// `None` if the shape is out of range.
    pub fn new(shape: Shape, level: Level, seed: u64) -> Option<Self> {
        let puzzle = generate(shape, level, &mut Rng::new(seed))?;
        let board = vec![OPEN; puzzle.grid.edges.len()];
        Some(Game { puzzle, board, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn grid(&self) -> &Grid {
        &self.puzzle.grid
    }
    /// Every edge: `OPEN`, `LINE`, or `NONE`.
    pub fn board(&self) -> &[u8] {
        &self.board
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// The loop is drawn. Ruling out the rest is up to the player.
    pub fn solved(&self) -> bool {
        self.board.iter().zip(&self.puzzle.solution).all(|(&b, &s)| (b == LINE) == (s == LINE))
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

    /// Make every edge listed this, as one move.
    pub fn fill(&mut self, edges: &[usize], what: u8) -> bool {
        if what > NONE || self.solved() {
            return false;
        }
        let mut board = self.board.clone();
        for &e in edges {
            if let Some(edge) = board.get_mut(e) {
                *edge = what;
            }
        }
        self.commit(board)
    }

    /// `fill` in place of the last move, as when an edge is tapped more than once. Undo then
    /// goes back to before the first tap. If the last move changed any other edge, it stays,
    /// and this is a move of its own.
    pub fn refill(&mut self, edges: &[usize], what: u8) -> bool {
        if self.solved() {
            return false;
        }
        let same = |board: &Vec<u8>| differences(board, &self.board).iter().all(|e| edges.contains(e));
        if let Some(board) = self.undo.pop_if(|board| same(board)) {
            self.board = board;
            self.redo.clear();
        }
        self.fill(edges, what)
    }

    /// Clear every edge that `mistakes` lists.
    pub fn clear_mistakes(&mut self) -> bool {
        self.fill(&self.mistakes(), OPEN)
    }

    /// Back to nothing drawn. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(vec![OPEN; self.board.len()])
    }

    /// Returns the edges that changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(board) = self.undo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.board, board);
        let changed = differences(&old, &self.board);
        self.redo.push(old);
        changed
    }

    /// Returns the edges that changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(board) = self.redo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.board, board);
        let changed = differences(&old, &self.board);
        self.undo.push(old);
        changed
    }

    pub fn clashes(&self) -> Clashes {
        if self.solved() {
            return Clashes::default();
        }
        let grid = self.grid();
        let count = |edges: &[usize], what: u8| edges.iter().filter(|&&e| self.board[e] == what).count();
        let faces = (0..grid.faces.len()).filter(|&f| {
            let edges = &grid.faces[f].edges;
            let lines = count(edges, LINE);
            self.puzzle.clues[f].is_some_and(|c| lines > c as usize || lines + count(edges, OPEN) < c as usize)
        });
        let dots = (0..grid.dots.len()).filter(|&d| {
            let edges = &grid.dots[d].edges;
            let lines = count(edges, LINE);
            lines > 2 || lines == 1 && count(edges, OPEN) == 0
        });
        Clashes { faces: faces.collect(), dots: dots.collect(), edges: self.closed() }
    }

    /// The edges of every loop that's closed. A branch isn't part of one.
    fn closed(&self) -> Vec<usize> {
        let grid = self.grid();
        let mut left: Vec<bool> = self.board.iter().map(|&b| b == LINE).collect();
        // Take away loose ends until there are none.
        let mut ends: Vec<usize> = (0..grid.dots.len()).collect();
        while let Some(d) = ends.pop() {
            let mut on = grid.dots[d].edges.iter().filter(|&&e| left[e]);
            if let (Some(&e), None) = (on.next(), on.next()) {
                left[e] = false;
                ends.extend(grid.edges[e].dots);
            }
        }
        (0..left.len()).filter(|&e| left[e]).collect()
    }

    /// Edges drawn that aren't on the loop, and ones ruled out that are.
    pub fn mistakes(&self) -> Vec<usize> {
        let s = &self.puzzle.solution;
        (0..s.len()).filter(|&e| self.board[e] != OPEN && self.board[e] != s[e]).collect()
    }

    /// The easiest next step. `None` when solved, or while an edge is wrong, since nothing
    /// sound follows from a mistake.
    pub fn hint(&self) -> Option<Step> {
        if self.solved() || !self.mistakes().is_empty() {
            return None;
        }
        Solver::new(self.grid()).next(&self.puzzle.clues, &self.board)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let Puzzle { grid, clues, solution, level } = &self.puzzle;
        let Shape { kind, w, h, patch } = grid.shape;
        let mut out = vec![SAVE_VERSION, kind as u8, *level as u8];
        for n in [w, h, patch, grid.faces.len() as u16, grid.edges.len() as u16] {
            out.extend(n.to_le_bytes());
        }
        out.extend(clues.iter().map(|c| c.unwrap_or(BLANK)));
        out.extend(pack(solution));
        out.extend(pack(&self.board));
        for boards in [&self.undo, &self.redo] {
            out.extend((boards.len() as u32).to_le_bytes());
            out.extend(boards.iter().flat_map(|b| pack(b)));
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[SAVE_VERSION, kind, level] = r.take(3)? else { return None };
        let (kind, level) = (Kind::from_u8(kind)?, Level::from_u8(level)?);
        let shape = Shape { kind, w: r.number()?, h: r.number()?, patch: r.number()? };
        let (faces, edges) = (r.number()? as usize, r.number()? as usize);
        let grid = Grid::new(shape)?;
        if grid.faces.len() != faces || grid.edges.len() != edges {
            return None;
        }
        let clues: Vec<Clue> = r.take(faces)?.iter().map(|&c| (c != BLANK).then_some(c)).collect();
        let solution = r.board(edges)?;
        let agrees = clues.iter().zip(count(&grid, &solution)).all(|(c, n)| c.is_none_or(|c| c == n));
        if !agrees || solution.contains(&OPEN) || !Solver::new(&grid).finished(&clues, &solution) {
            return None;
        }
        let board = r.board(edges)?;
        let undo = r.boards(edges)?;
        let redo = r.boards(edges)?;
        r.0.is_empty().then_some(Game { puzzle: Puzzle { grid, level, clues, solution }, board, undo, redo })
    }
}

fn differences(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len()).filter(|&e| a[e] != b[e]).collect()
}

/// Four edges to a byte.
fn pack(board: &[u8]) -> Vec<u8> {
    board.chunks(4).map(|four| four.iter().rev().fold(0, |byte, &b| byte << 2 | b)).collect()
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn number(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn board(&mut self, edges: usize) -> Option<Vec<u8>> {
        let bytes = self.take(edges.div_ceil(4))?;
        let board: Vec<u8> = (0..edges).map(|e| bytes[e / 4] >> (e % 4 * 2) & 3).collect();
        board.iter().all(|&b| b <= NONE).then_some(board)
    }
    fn boards(&mut self, edges: usize) -> Option<Vec<Vec<u8>>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.board(edges)).collect()
    }
}
