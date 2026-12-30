//! What each level is made of, and boards and goals for it.
//!
//! More colors make a board harder: there are fewer swaps, and shorter chain reactions. How many
//! points a board is good for depends a lot on what's waiting above it. So each one is played through a
//! number of times first, looking at a few swaps each time, and its goal comes from how that went.
//! That makes every board about as hard as the others at its level, and shows its goal can be reached.

use crate::board::{Board, Endless, Setup};
use crate::solver::play;
use dally_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

/// Games played on a board to set its goal, and how many swaps are looked at for each move.
const GAMES: usize = 40;
const PICKS: usize = 3;
/// Goals are a multiple of this.
const ROUND: u32 = 50;

impl Level {
    pub fn from_u8(n: u8) -> Option<Self> {
        LEVELS.get(n as usize).copied()
    }

    /// Columns and rows.
    pub const fn size(self) -> (usize, usize) {
        match self {
            Level::Easy => (6, 7),
            Level::Medium | Level::Hard => (7, 8),
        }
    }

    pub const fn colors(self) -> usize {
        match self {
            Level::Easy => 4,
            Level::Medium => 5,
            Level::Hard => 6,
        }
    }

    /// Tiles in all, for each one on the board at the start. The rest wait above it.
    pub const fn times(self) -> usize {
        match self {
            Level::Easy => 4, // it goes quickly
            Level::Medium | Level::Hard => 3,
        }
    }

    pub const fn tiles(self) -> usize {
        let (columns, rows) = self.size();
        columns * rows * self.times()
    }

    /// Out of 100 of the games played on a board, how many fall short of its goal.
    const fn short(self) -> usize {
        match self {
            Level::Easy => 20,
            Level::Medium => 50,
            Level::Hard => 75,
        }
    }

    /// The board and what's waiting above it, from all the tiles: up each column in turn, then the
    /// others in the order they come. `None` if they're wrong for the level, or already lined up.
    pub(crate) fn lay_out(self, tiles: &[u8]) -> Option<(Board, Setup)> {
        let (columns, rows) = self.size();
        let known = tiles.iter().all(|&t| (1..=self.colors()).contains(&(t as usize)));
        (known && tiles.len() == self.tiles()).then_some(())?;
        let (first, supply) = tiles.split_at(columns * rows);
        let board = Board::new(first.chunks(rows))?;
        (!board.has_line()).then(|| (board, Setup { columns, rows, supply: supply.to_vec(), endless: None }))
    }
}

/// A board with no end to the tiles above it, and no goal.
pub fn deal_endless(level: Level, seed: u64) -> (Board, Setup) {
    let mut rng = Rng::new(seed);
    let (columns, rows) = level.size();
    let setup = Setup { columns, rows, supply: Vec::new(), endless: Some(Endless { seed, colors: level.colors() }) };
    loop {
        let tiles: Vec<u8> = (0..columns * rows).map(|_| 1 + rng.below(level.colors()) as u8).collect();
        let board = Board::new(tiles.chunks(rows)).expect("it fits");
        if !board.has_line() && board.swaps().next().is_some() {
            return (board, setup);
        }
    }
}

/// A board, what waits above it, and its goal.
pub fn deal(level: Level, rng: &mut Rng) -> (Board, Setup, u32) {
    let mut tiles: Vec<u8> = (0..level.tiles()).map(|i| (i % level.colors()) as u8 + 1).collect();
    loop {
        for i in (1..tiles.len()).rev() {
            tiles.swap(i, rng.below(i + 1));
        }
        let Some((board, setup)) = level.lay_out(&tiles) else { continue };
        let mut points: Vec<u32> = (0..GAMES).map(|_| play(&board, &setup, PICKS, rng).points()).collect();
        points.sort();
        let goal = points[GAMES * level.short() / 100] / ROUND * ROUND;
        if goal > 0 {
            return (board, setup, goal);
        }
    }
}
