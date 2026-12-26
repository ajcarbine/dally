//! Playable game state: bridges and marks, unlimited undo and redo, checking, and
//! hints. Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::grid::{Grid, Island, NONE};
use crate::solver::{Level, Solver, Step};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    /// What's on each way: 0 to 2 bridges, or `NONE`. Bridges never cross.
    board: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

/// What breaks a rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clashes {
    /// Islands with too many bridges, or no room left for enough.
    pub islands: Vec<usize>,
    /// Islands joined to each other that can't be joined to the rest.
    pub cut_off: Vec<usize>,
}

impl Game {
    /// `None` if the size is out of range.
    pub fn new(w: usize, h: usize, level: Level, seed: u64) -> Option<Self> {
        let puzzle = generate(w, h, level, &mut Rng::new(seed))?;
        let board = vec![0; puzzle.grid.ways.len()];
        Some(Game { puzzle, board, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn grid(&self) -> &Grid {
        &self.puzzle.grid
    }
    pub fn board(&self) -> &[u8] {
        &self.board
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// The board without its marks.
    fn bridges(&self) -> Vec<u8> {
        self.board.iter().map(|&b| if b == NONE { 0 } else { b }).collect()
    }
    /// Every bridge is in place. Marks are only for the player.
    pub fn solved(&self) -> bool {
        self.bridges() == self.puzzle.solution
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

    /// Put this on each way listed, as one move. It does nothing if bridges would then cross, or
    /// if it's more than an island at either end has a number for.
    pub fn fill(&mut self, ways: &[(usize, u8)]) -> bool {
        if self.solved() {
            return false;
        }
        let mut board = self.board.clone();
        for &(k, what) in ways {
            if let Some(b) = board.get_mut(k) {
                *b = what;
            }
        }
        allowed(self.grid(), &board) && self.commit(board)
    }

    /// `fill` in place of the last move, as when a way is tapped more than once. Undo then goes
    /// back to before the first tap. If the last move changed any other way, it stays, and this
    /// is a move of its own.
    pub fn refill(&mut self, ways: &[(usize, u8)]) -> bool {
        let same = |board: &Vec<u8>| differences(board, &self.board).iter().all(|c| ways.iter().any(|w| w.0 == *c));
        if self.solved() || !self.undo.last().is_some_and(same) {
            return self.fill(ways);
        }
        let before = self.clone();
        self.board = self.undo.pop().expect("it was just there");
        self.redo.clear();
        let back = ways.iter().all(|&(k, what)| self.board.get(k) == Some(&what));
        let moved = self.fill(ways);
        if !moved && !back {
            *self = before;
        }
        moved
    }

    /// Empty every way that `mistakes` lists.
    pub fn clear_mistakes(&mut self) -> bool {
        self.fill(&self.mistakes().into_iter().map(|k| (k, 0)).collect::<Vec<_>>())
    }

    /// Back to an empty board. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(vec![0; self.board.len()])
    }

    /// Returns the ways that changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(board) = self.undo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.board, board);
        let changed = differences(&old, &self.board);
        self.redo.push(old);
        changed
    }

    /// Returns the ways that changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(board) = self.redo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.board, board);
        let changed = differences(&old, &self.board);
        self.undo.push(old);
        changed
    }

    /// The ways that a bridge crosses.
    pub fn blocked(&self) -> Vec<usize> {
        let bridges = self.bridges();
        let ways = self.grid().ways.iter().enumerate();
        ways.filter(|(_, way)| way.crosses.iter().any(|&c| bridges[c] > 0)).map(|(k, _)| k).collect()
    }

    pub fn clashes(&self) -> Clashes {
        let grid = self.grid();
        let bridges = self.bridges();
        let blocked = self.blocked();
        let left = |i: usize| grid.number(i).saturating_sub(grid.count(&bridges, i));
        // How many more a way could take.
        let more = |k: usize| {
            let [a, b] = grid.ways[k].ends;
            let shut = self.board[k] == NONE || blocked.contains(&k);
            if shut { 0 } else { left(a).min(left(b)).min(2 - bridges[k] as usize) }
        };
        let wrong = |&i: &usize| {
            let has = grid.count(&bridges, i);
            has > grid.number(i) || grid.at[i].iter().map(|&k| more(k)).sum::<usize>() < left(i)
        };
        let islands: Vec<usize> = (0..grid.islands.len()).filter(wrong).collect();
        let groups = grid.groups(|k| bridges[k] > 0);
        let sizes: Vec<usize> = groups.iter().map(|g| g.len()).collect();
        let joined = groups.len() == 1;
        // One that has something wrong already shows it.
        let mut cut: Vec<_> = groups
            .into_iter()
            .filter(|g| !joined && g.iter().all(|i| !islands.contains(&i) && grid.at[i].iter().all(|&k| {
                more(k) == 0 || grid.ways[k].ends.iter().all(|&end| g.contains(end))
            })))
            .collect();
        // With all of them cut off, the biggest is the one the others should have joined.
        if cut.len() == sizes.len() {
            let biggest = (0..cut.len()).max_by_key(|&g| sizes[g]);
            biggest.map(|g| cut.remove(g));
        }
        let mut cut_off: Vec<usize> = cut.into_iter().flat_map(|g| g.iter().collect::<Vec<_>>()).collect();
        cut_off.sort_unstable();
        Clashes { islands, cut_off }
    }

    /// The islands that have all their bridges, and no more.
    pub fn done(&self) -> Vec<usize> {
        let bridges = self.bridges();
        (0..self.grid().islands.len()).filter(|&i| self.grid().count(&bridges, i) == self.grid().number(i)).collect()
    }

    /// Ways with too many bridges, and those marked as having none that need some. One bridge
    /// where there should be two isn't wrong, only unfinished.
    pub fn mistakes(&self) -> Vec<usize> {
        let wrong = |&k: &usize| {
            let right = self.puzzle.solution[k];
            if self.board[k] == NONE { right > 0 } else { self.board[k] > right }
        };
        (0..self.board.len()).filter(wrong).collect()
    }

    /// The easiest next step. `None` when solved, or while a way is wrong, since nothing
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
        let mut squares = vec![0; grid.w * grid.h];
        grid.islands.iter().for_each(|i| squares[i.y * grid.w + i.x] = i.number);
        out.extend(squares);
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
        let squares = r.take(w * h)?.iter().enumerate().filter(|(_, n)| **n > 0);
        let grid = Grid::new(w, h, squares.map(|(c, &number)| Island { x: c % w, y: c / w, number }).collect())?;
        // The level and the solution follow from the islands, so they aren't saved.
        let (level, solution) = Solver::new(&grid).level()?;
        let board = r.board(&grid)?;
        let undo = r.boards(&grid)?;
        let redo = r.boards(&grid)?;
        r.0.is_empty().then_some(Game { puzzle: Puzzle { grid, level, solution }, board, undo, redo })
    }
}

/// No bridges cross, and each way has a number of them it could have.
fn allowed(grid: &Grid, board: &[u8]) -> bool {
    let bridge = |k: usize| (1..NONE).contains(&board[k]);
    grid.ways.iter().enumerate().all(|(k, way)| {
        (board[k] == NONE || board[k] <= way.most) && !(bridge(k) && way.crosses.iter().any(|&c| bridge(c)))
    })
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
    fn board(&mut self, grid: &Grid) -> Option<Vec<u8>> {
        let board = self.take(grid.ways.len())?;
        allowed(grid, board).then(|| board.to_vec())
    }
    fn boards(&mut self, grid: &Grid) -> Option<Vec<Vec<u8>>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.board(grid)).collect()
    }
}
