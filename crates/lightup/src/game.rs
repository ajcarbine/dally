//! Playable game state: bulbs and marks, unlimited undo and redo, checking, and
//! hints. Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::grid::{Grid, Set, Square};
use crate::solver::{Level, Solver, Step, BULB, EMPTY, MARK};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    /// `EMPTY` for walls.
    board: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

/// What breaks a rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clashes {
    /// Bulbs that shine on each other.
    pub bulbs: Vec<usize>,
    /// Numbers with too many bulbs, or too few squares left for them.
    pub numbers: Vec<usize>,
}

impl Game {
    /// `None` if the size is out of range.
    pub fn new(w: usize, h: usize, level: Level, seed: u64) -> Option<Self> {
        let puzzle = generate(w, h, level, &mut Rng::new(seed))?;
        Some(Game { puzzle, board: vec![EMPTY; w * h], undo: Vec::new(), redo: Vec::new() })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn grid(&self) -> &Grid {
        &self.puzzle.grid
    }
    /// Every square: `EMPTY`, `BULB`, or `MARK`.
    pub fn board(&self) -> &[u8] {
        &self.board
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn all(&self, what: u8) -> Set {
        self.grid().open.iter().filter(|&c| self.board[c] == what).collect()
    }
    /// Every bulb is placed. Marks are only for the player.
    pub fn solved(&self) -> bool {
        self.all(BULB) == self.puzzle.solution
    }
    /// The squares with light on them.
    pub fn lit(&self) -> Vec<usize> {
        self.grid().lit(self.all(BULB)).iter().collect()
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

    /// Put this in every square listed, as one move. Walls stay as they are.
    pub fn fill(&mut self, squares: &[usize], what: u8) -> bool {
        if what > MARK || self.solved() {
            return false;
        }
        let mut board = self.board.clone();
        for &c in squares {
            if self.grid().squares.get(c) == Some(&Square::Open) {
                board[c] = what;
            }
        }
        self.commit(board)
    }

    /// `fill` in place of the last move, as when a square is tapped more than once. Undo
    /// then goes back to before the first tap. If the last move changed any other square,
    /// it stays, and this is a move of its own.
    pub fn refill(&mut self, squares: &[usize], what: u8) -> bool {
        if self.solved() {
            return false;
        }
        let same = |board: &Vec<u8>| differences(board, &self.board).iter().all(|c| squares.contains(c));
        if let Some(board) = self.undo.pop_if(|board| same(board)) {
            self.board = board;
            self.redo.clear();
        }
        self.fill(squares, what)
    }

    /// Empty every square that `mistakes` lists.
    pub fn clear_mistakes(&mut self) -> bool {
        self.fill(&self.mistakes(), EMPTY)
    }

    /// Back to an empty board. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(vec![EMPTY; self.board.len()])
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

    pub fn clashes(&self) -> Clashes {
        let grid = self.grid();
        let bulbs = self.all(BULB);
        let free = grid.open - grid.lit(bulbs) - self.all(MARK);
        let wrong = |&(wall, n): &(usize, usize)| {
            let has = (grid.sides[wall] & bulbs).len();
            has > n || has + (grid.sides[wall] & free).len() < n
        };
        Clashes {
            bulbs: bulbs.iter().filter(|&b| (grid.reach[b] & bulbs).len() > 1).collect(),
            numbers: grid.numbers().filter(wrong).map(|(wall, _)| wall).collect(),
        }
    }

    /// The numbers that have their bulbs. A 0 has them from the start, so it isn't done until
    /// every square it touches is lit or marked.
    pub fn done(&self) -> Vec<usize> {
        let grid = self.grid();
        let bulbs = self.all(BULB);
        let settled = grid.lit(bulbs) | self.all(MARK);
        let done = |&(wall, n): &(usize, usize)| {
            let sides = grid.sides[wall];
            (sides & bulbs).len() == n && (n > 0 || (sides - settled).is_empty())
        };
        grid.numbers().filter(done).map(|(wall, _)| wall).collect()
    }

    /// Bulbs in the wrong place, and marks where one goes.
    pub fn mistakes(&self) -> Vec<usize> {
        let bulb = |c: usize| self.puzzle.solution.contains(c);
        (0..self.board.len()).filter(|&c| self.board[c] == if bulb(c) { MARK } else { BULB }).collect()
    }

    /// The easiest next step. `None` when solved, or while a square is wrong, since nothing
    /// sound follows from a mistake.
    pub fn hint(&self) -> Option<Step> {
        if self.solved() || !self.mistakes().is_empty() {
            return None;
        }
        Solver::new(self.grid()).next(&self.board)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let grid = self.grid();
        let mut out = vec![SAVE_VERSION, grid.w as u8, grid.h as u8];
        out.extend(grid.squares.iter().map(|&s| code(s)));
        out.extend(&self.board);
        for boards in [&self.undo, &self.redo] {
            out.extend((boards.len() as u32).to_le_bytes());
            out.extend(boards.iter().flatten());
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[SAVE_VERSION, w, h] = r.take(3)? else { return None };
        let (w, h) = (w as usize, h as usize);
        let squares = r.take(w * h)?.iter().map(|&s| square(s)).collect::<Option<_>>()?;
        let grid = Grid::new(w, h, squares)?;
        // The level and the solution follow from the walls, so they aren't saved.
        let (level, solution) = Solver::new(&grid).level()?;
        let board = r.board(&grid)?;
        let undo = r.boards(&grid)?;
        let redo = r.boards(&grid)?;
        r.0.is_empty().then_some(Game { puzzle: Puzzle { grid, level, solution }, board, undo, redo })
    }
}

/// 0 for open, 1 for a plain wall, and 2 more than its number for any other.
pub fn code(s: Square) -> u8 {
    match s {
        Square::Open => 0,
        Square::Wall(None) => 1,
        Square::Wall(Some(n)) => n + 2,
    }
}
fn square(code: u8) -> Option<Square> {
    match code {
        0 => Some(Square::Open),
        1 => Some(Square::Wall(None)),
        2..=6 => Some(Square::Wall(Some(code - 2))),
        _ => None,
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
    /// A board with nothing on its walls.
    fn board(&mut self, grid: &Grid) -> Option<Vec<u8>> {
        let board = self.take(grid.squares.len())?;
        let ok = board.iter().enumerate().all(|(c, &b)| b <= if grid.open.contains(c) { MARK } else { EMPTY });
        ok.then(|| board.to_vec())
    }
    fn boards(&mut self, grid: &Grid) -> Option<Vec<Vec<u8>>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.board(grid)).collect()
    }
}
