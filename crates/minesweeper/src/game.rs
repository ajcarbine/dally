//! Playable game state: first-click generation, flood fill, chording,
//! flags, undo (including after a fatal click) and solver-backed hints.

use crate::generator;
use crate::grid::Grid;
use crate::rng::Rng;
use crate::solver::{self, Oracle, UNKNOWN};

/// Cell codes exposed to the UI. `0..=8` is an opened square's number.
pub mod cell {
    pub const HIDDEN: u8 = 9;
    pub const FLAG: u8 = 10;
    /// Another mine, once the player asks to see them after hitting one.
    pub const MINE: u8 = 11;
    /// The mine that was clicked.
    pub const EXPLODED: u8 = 12;
    /// A flag on a square that was not a mine (shown with the mines).
    pub const WRONG_FLAG: u8 = 13;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    /// No click yet; the layout is generated on the first reveal.
    Ready = 0,
    Playing = 1,
    Won = 2,
    Lost = 3,
}

impl Status {
    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Status::Ready,
            1 => Status::Playing,
            2 => Status::Won,
            3 => Status::Lost,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    grid: Grid,
    nmines: usize,
    unique: bool,
    /// Places the mines, along with the first click. 0 in a game that was started before saves kept it.
    seed: u64,
    mines: Option<Vec<bool>>,
    board: Vec<u8>,
    status: Status,
    history: Vec<(Vec<u8>, Status)>,
}

impl Game {
    /// A new game. Mines are placed on the first reveal, so the first click
    /// is always an opening. With `unique`, the board can be solved from
    /// there by logic alone (Tatham's guarantee).
    pub fn new(width: usize, height: usize, nmines: usize, seed: u64, unique: bool) -> Self {
        let grid = Grid::square(width, height);
        // Leave room for the 3x3 starting area.
        let max = grid.len().saturating_sub(9);
        let n = grid.len();
        Game {
            grid,
            nmines: nmines.min(max),
            unique,
            seed,
            mines: None,
            board: vec![cell::HIDDEN; n],
            status: Status::Ready,
            history: Vec::new(),
        }
    }

    pub fn width(&self) -> usize {
        self.grid.width
    }
    pub fn height(&self) -> usize {
        self.grid.height
    }
    pub fn mine_count(&self) -> usize {
        self.nmines
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn board(&self) -> &[u8] {
        &self.board
    }
    pub fn flag_count(&self) -> usize {
        self.board.iter().filter(|&&c| c == cell::FLAG).count()
    }
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty() && self.status != Status::Won
    }
    pub fn is_over(&self) -> bool {
        matches!(self.status, Status::Won | Status::Lost)
    }

    fn snapshot(&mut self) {
        self.history.push((self.board.clone(), self.status));
    }

    fn neighbor_count(&self, tile: usize) -> u8 {
        let mines = self.mines.as_ref().expect("layout generated");
        self.grid.neighbors(tile).iter().filter(|&&n| mines[n]).count() as u8
    }

    /// Open a hidden, unflagged square. Returns the squares opened, in
    /// flood-fill order (useful for animating the cascade).
    pub fn reveal(&mut self, tile: usize) -> Vec<usize> {
        if self.is_over() || self.board[tile] != cell::HIDDEN {
            return Vec::new();
        }
        self.snapshot();
        if self.mines.is_none() {
            self.mines = Some(generator::generate(&self.grid, self.nmines, tile, self.unique, &mut Rng::new(self.seed)));
        }
        self.status = Status::Playing;
        let opened = self.open_from(&[tile]);
        self.finish_move();
        opened
    }

    /// On an opened number whose flags are all placed, open every other
    /// neighbor. Returns the squares opened.
    pub fn chord(&mut self, tile: usize) -> Vec<usize> {
        if self.is_over() || self.board[tile] > 8 || self.board[tile] == 0 {
            return Vec::new();
        }
        let nb = self.grid.neighbors(tile);
        let flags = nb.iter().filter(|&&n| self.board[n] == cell::FLAG).count();
        if flags != self.board[tile] as usize {
            return Vec::new();
        }
        let targets: Vec<usize> = nb.iter().copied().filter(|&n| self.board[n] == cell::HIDDEN).collect();
        if targets.is_empty() {
            return Vec::new();
        }
        self.snapshot();
        let opened = self.open_from(&targets);
        self.finish_move();
        opened
    }

    /// Toggle a flag on a hidden square. Returns whether anything changed.
    pub fn toggle_flag(&mut self, tile: usize) -> bool {
        if self.is_over() || self.status == Status::Ready {
            return false;
        }
        let next = match self.board[tile] {
            cell::HIDDEN => cell::FLAG,
            cell::FLAG => cell::HIDDEN,
            _ => return false,
        };
        self.snapshot();
        self.board[tile] = next;
        true
    }

    /// Undo the last move — including the one that hit a mine.
    pub fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        let (board, status) = self.history.pop().unwrap();
        self.board = board;
        self.status = status;
        true
    }

    fn open_from(&mut self, starts: &[usize]) -> Vec<usize> {
        let mines = self.mines.as_ref().unwrap();
        if let Some(&boom) = starts.iter().find(|&&t| mines[t]) {
            self.status = Status::Lost;
            self.board[boom] = cell::EXPLODED;
            return vec![boom];
        }
        let mut opened = Vec::new();
        let mut queue = std::collections::VecDeque::new();
        for &t in starts {
            if self.board[t] == cell::HIDDEN {
                self.board[t] = self.neighbor_count(t);
                opened.push(t);
                queue.push_back(t);
            }
        }
        while let Some(t) = queue.pop_front() {
            if self.board[t] != 0 {
                continue;
            }
            for i in 0..self.grid.neighbors(t).len() {
                let n = self.grid.neighbors(t)[i];
                if self.board[n] == cell::HIDDEN {
                    self.board[n] = self.neighbor_count(n);
                    opened.push(n);
                    queue.push_back(n);
                }
            }
        }
        opened
    }

    fn finish_move(&mut self) {
        // After a mine, the rest stay hidden, so undoing gives nothing away.
        if self.status == Status::Lost {
            return;
        }
        let mines = self.mines.as_ref().unwrap();
        let covered = self.board.iter().filter(|&&c| c == cell::HIDDEN || c == cell::FLAG).count();
        if covered == mines.iter().filter(|&&m| m).count() {
            self.status = Status::Won;
            for c in self.board.iter_mut() {
                if *c == cell::HIDDEN {
                    *c = cell::FLAG;
                }
            }
        }
    }

    /// After hitting a mine, show the others, and which flags were wrong.
    /// It isn't a move: undo still goes back to before the hit, with
    /// everything hidden again.
    pub fn show_mines(&mut self) -> bool {
        if self.status != Status::Lost {
            return false;
        }
        let mines = self.mines.as_ref().expect("layout generated");
        for (c, &mine) in self.board.iter_mut().zip(mines) {
            match (*c, mine) {
                (cell::HIDDEN, true) => *c = cell::MINE,
                (cell::FLAG, false) => *c = cell::WRONG_FLAG,
                _ => {}
            }
        }
        true
    }

    /// A square the player can prove is safe from what's on the board (their
    /// flags are ignored, since they may be wrong). `None` before the first
    /// click or once the game is over.
    pub fn hint(&self) -> Option<usize> {
        if self.status != Status::Playing {
            return None;
        }
        let mines = self.mines.as_ref()?;
        let mut board: Vec<i8> =
            self.board.iter().map(|&c| if c <= 8 { c as i8 } else { UNKNOWN }).collect();

        struct HintOracle<'a> {
            grid: &'a Grid,
            mines: &'a [bool],
            game_board: &'a [u8],
            found: Option<usize>,
        }
        impl Oracle for HintOracle<'_> {
            fn open(&mut self, tile: usize) -> i8 {
                if self.found.is_none() && self.game_board[tile] > 8 {
                    self.found = Some(tile);
                }
                self.grid.neighbors(tile).iter().filter(|&&n| self.mines[n]).count() as i8
            }
        }

        let mut oracle = HintOracle { grid: &self.grid, mines, game_board: &self.board, found: None };
        solver::solve(&self.grid, Some(self.nmines as i32), &mut board, &mut oracle);
        oracle.found
    }

    /// Compact binary snapshot for persisting an in-progress game.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![1u8]; // format version
        for v in [self.grid.width, self.grid.height, self.nmines] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        out.push(self.unique as u8);
        out.push(self.status as u8);
        match &self.mines {
            None => out.push(0),
            Some(m) => {
                out.push(1);
                let mut bits = vec![0u8; m.len().div_ceil(8)];
                for (i, &b) in m.iter().enumerate() {
                    if b {
                        bits[i / 8] |= 1 << (i % 8);
                    }
                }
                out.extend(bits);
            }
        }
        out.extend_from_slice(&self.board);
        out.extend(self.seed.to_le_bytes());
        out
    }

    /// Restore from `save` output. `None` if the data is damaged, or if it's from before
    /// saves kept the seed and has no mines yet, since nothing says where they'd go.
    pub fn load(data: &[u8]) -> Option<Self> {
        let rd16 = |i: usize| Some(u16::from_le_bytes([*data.get(i)?, *data.get(i + 1)?]) as usize);
        if *data.first()? != 1 {
            return None;
        }
        let (w, h, n) = (rd16(1)?, rd16(3)?, rd16(5)?);
        let mut g = Game::new(w, h, n, 0, *data.get(7)? != 0);
        g.status = Status::from_u8(*data.get(8)?)?;
        let len = w * h;
        let mut p = 10;
        if *data.get(9)? == 1 {
            let bits = data.get(p..p + len.div_ceil(8))?;
            g.mines = Some((0..len).map(|i| bits[i / 8] & (1 << (i % 8)) != 0).collect());
            p += len.div_ceil(8);
        }
        g.board = data.get(p..p + len)?.to_vec();
        match data.get(p + len..)? {
            [] if g.mines.is_none() => return None,
            [] => {}
            seed => g.seed = u64::from_le_bytes(seed.try_into().ok()?),
        }
        Some(g)
    }
}
