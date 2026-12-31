//! What each level is made of, and boards for it.
//!
//! More colors make a board harder: there are fewer swaps, and shorter chain reactions. Each swap
//! makes fewer points too, so a lower goal can still take longer to reach.

use crate::board::{Board, Setup};
use dally_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(n: u8) -> Option<Self> {
        LEVELS.get(n as usize).copied()
    }

    /// Columns and rows.
    pub const fn size(self) -> (usize, usize) {
        match self {
            Level::Easy => (7, 9),
            Level::Medium | Level::Hard => (8, 10),
        }
    }

    pub const fn colors(self) -> usize {
        match self {
            Level::Easy => 4,
            Level::Medium => 5,
            Level::Hard => 6,
        }
    }

    /// The points that finish a board.
    pub const fn goal(self) -> u32 {
        match self {
            Level::Easy => 20_000,
            Level::Medium => 11_000,
            Level::Hard => 6_500,
        }
    }
}

/// A board with something to swap and nothing lined up yet, and what picks the tiles that drop in.
pub fn deal(level: Level, seed: u64) -> (Board, Setup) {
    let mut rng = Rng::new(seed);
    let (columns, rows) = level.size();
    let setup = Setup { columns, rows, colors: level.colors(), seed };
    loop {
        let tiles: Vec<u8> = (0..columns * rows).map(|_| 1 + rng.below(level.colors()) as u8).collect();
        let board = Board::new(tiles.chunks(rows)).expect("it fits");
        if !board.has_line() && board.swaps().next().is_some() {
            return (board, setup);
        }
    }
}
