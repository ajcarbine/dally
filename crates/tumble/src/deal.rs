//! What each level is made of, and boards for it.
//!
//! More colors make a board harder: there are fewer swaps, and shorter chain reactions. So do squares that
//! have to be cleared twice.

use crate::board::{Board, Setup, Spot};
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

    /// An endless game on Hard has one more. With squares to uncover, too few swaps would reach them.
    pub const fn colors(self, endless: bool) -> usize {
        match self {
            Level::Easy => 4,
            Level::Hard if endless => 6,
            Level::Medium | Level::Hard => 5,
        }
    }

    /// How many times a tile has to go from each covered square.
    pub const fn layers(self) -> u8 {
        match self {
            Level::Easy | Level::Medium => 1,
            Level::Hard => 2,
        }
    }
}

/// How many ways there are to lay out the covered squares.
pub const LAYOUTS: usize = 11;

/// Whether a square starts covered. Every layout is the same on the left and right.
pub fn is_covered(layout: usize, (columns, rows): (usize, usize), (x, y): (usize, usize)) -> bool {
    // How far it is from the nearest edge each way, and from the middle, where 2 is a whole square.
    let (side, end) = (x.min(columns - 1 - x), y.min(rows - 1 - y));
    let (across, up) = ((2 * x).abs_diff(columns - 1), (2 * y).abs_diff(rows - 1));
    match layout {
        0 => side + end < 3,                                     // corners
        1 => side == 0 || end == 0,                              // the edge
        2 => y < 3,                                              // the bottom
        3 => across + up <= 8,                                   // a diamond
        4 => side < 2 && end > 0,                                // both sides
        5 => across <= 2 || up <= 2,                             // a cross
        6 => (side + y) % 2 == 0 && end > 0,                     // a checkerboard
        7 => side == 1 && end > 0 || end == 1 && side > 0,       // a ring
        8 => end % 3 == 1,                                       // stripes
        9 => (across..across + 7).contains(&y),                  // a V
        _ => (1..3).contains(&side) && (1..4).contains(&end),    // four blocks
    }
}

/// A board with something to swap and nothing lined up yet, and what picks the tiles that drop in.
/// Unless it's endless, some squares are covered.
pub fn deal(level: Level, endless: bool, seed: u64) -> (Board, Setup) {
    let mut rng = Rng::new(seed);
    let (columns, rows) = level.size();
    let colors = level.colors(endless);
    let setup = Setup { columns, rows, colors, seed };
    let mut board = loop {
        let tiles: Vec<u8> = (0..columns * rows).map(|_| 1 + rng.below(colors) as u8).collect();
        let board = Board::new(tiles.chunks(rows)).expect("it fits");
        if !board.has_line() && board.swaps().next().is_some() {
            break board;
        }
    };
    if !endless {
        let layout = rng.below(LAYOUTS);
        for (x, y) in (0..columns).flat_map(|x| (0..rows).map(move |y| (x, y))) {
            if is_covered(layout, (columns, rows), (x, y)) {
                board.cover(Spot { x: x as u8, y: y as u8 }, level.layers());
            }
        }
    }
    (board, setup)
}
