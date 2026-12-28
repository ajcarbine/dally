//! What makes a board easy or hard, and which ones to make.
//!
//! The levels go by the fewest moves, whatever the size. Up to about 15, it's enough to keep
//! bringing the main block closer. Between 16 and 30, that stops working, and other blocks have to
//! go the long way around first. Past that, there's a lot more to look through, and the main block
//! has to back away as well, more often the longer it is. The gaps between levels keep them apart.
//!
//! The rest is up to chance: the shape of the main block, where the opening is, how many squares are
//! empty, and which blocks fill the rest. Each empty square makes the puzzles a lot shorter, so the
//! harder levels have fewer. A main block three squares long only goes out end first, and only
//! with three empty squares or more, since it needs all of its side clear to go sideways.

use crate::board::{Kind, Layout, Tray};
use crate::search::Reach;
use dally_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    Easy,
    Medium,
    Hard,
    Expert,
}

pub const LEVELS: [Level; 4] = [Level::Easy, Level::Medium, Level::Hard, Level::Expert];

impl Level {
    pub fn from_u8(n: u8) -> Option<Self> {
        LEVELS.get(n as usize).copied()
    }

    /// The least and most moves a board can take, going out included.
    pub const fn moves(self) -> (usize, usize) {
        match self {
            Level::Easy => (9, 15),
            Level::Medium => (21, 29),
            Level::Hard => (39, 56),
            Level::Expert => (76, 139),
        }
    }

    /// The fewest layouts a board has to have in reach. With only a few, there's nothing to
    /// choose between, however many moves it takes.
    const fn least(self) -> usize {
        match self {
            Level::Easy => 250,
            Level::Medium => 400,
            Level::Hard | Level::Expert => 600,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Size {
    Small,
    Medium,
    Large,
}

pub const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

impl Size {
    pub fn from_u8(n: u8) -> Option<Self> {
        SIZES.get(n as usize).copied()
    }

    /// Squares across and down.
    pub const fn squares(self) -> (usize, usize) {
        match self {
            Size::Small => (4, 4),
            Size::Medium => (4, 5),
            Size::Large => (5, 5),
        }
    }

    pub const fn choices(self) -> &'static [Choice] {
        match self {
            Size::Small => SMALL,
            Size::Medium => MEDIUM,
            Size::Large => LARGE,
        }
    }
}

/// What goes in a tray besides the main block. Small blocks fill whatever is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mix {
    pub empty: usize,
    pub tall: usize,
    pub wide: usize,
}

/// A main block and a number of empty squares that go well together.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    /// Squares across and down.
    pub main: (usize, usize),
    pub empty: usize,
    /// For each level, how many tall and wide blocks to have.
    mixes: [&'static [(usize, usize)]; 4],
}

impl Choice {
    pub fn mixes(&self, level: Level) -> impl ExactSizeIterator<Item = Mix> + '_ {
        self.mixes[level as usize].iter().map(|&(tall, wide)| Mix { empty: self.empty, tall, wide })
    }
}

const fn choice(main: (usize, usize), empty: usize, mixes: [&'static [(usize, usize)]; 4]) -> Choice {
    Choice { main, empty, mixes }
}

// Every mix was timed, with openings anywhere. These make a board in 40 ms or less on average on a
// desktop, and have the most boards to choose from.
const SMALL: &[Choice] = &[
    choice((2, 2), 2, [&[(0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (2, 1)], &[(0, 1), (0, 2), (0, 3), (1, 1), (2, 0), (3, 0)], &[(0, 3), (1, 1)], &[]]),
    choice((2, 2), 3, [&[(0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (2, 0)], &[(0, 1), (0, 2), (0, 3), (1, 1), (2, 0), (3, 0)], &[], &[]]),
    choice((2, 2), 4, [&[(0, 1), (0, 2), (0, 3), (1, 0), (1, 1), (2, 0)], &[], &[], &[]]),
    choice((1, 2), 2, [&[(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (3, 1)], &[(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (3, 1)], &[(1, 3), (1, 4), (2, 2), (2, 3), (3, 2), (4, 1)], &[(2, 3)]]),
    choice((1, 2), 3, [&[(0, 2), (0, 3), (1, 3), (2, 0), (2, 2), (3, 0)], &[(0, 4), (1, 3), (2, 2), (2, 3), (3, 1), (4, 1)], &[], &[]]),
    choice((1, 2), 4, [&[(0, 3), (0, 4), (1, 3), (2, 2), (3, 1), (4, 0)], &[(2, 3), (4, 1)], &[], &[]]),
    choice((2, 1), 2, [&[(0, 2), (1, 1), (1, 2), (1, 3), (2, 1), (2, 2)], &[(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (3, 1)], &[(1, 4), (2, 1), (2, 2), (2, 3), (3, 1), (3, 2)], &[(3, 2)]]),
    choice((2, 1), 3, [&[(0, 2), (0, 3), (1, 3), (2, 0), (2, 2), (3, 0)], &[(1, 3), (1, 4), (2, 2), (2, 3), (3, 1), (3, 2)], &[], &[]]),
    choice((2, 1), 4, [&[(0, 1), (0, 4), (1, 3), (2, 2), (3, 0), (3, 1)], &[(1, 4), (3, 2)], &[], &[]]),
    choice((1, 3), 3, [&[(0, 1), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1)], &[(0, 1), (0, 2), (1, 1), (1, 2), (2, 1), (2, 2)], &[], &[]]),
    choice((1, 3), 4, [&[(0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (2, 1)], &[(0, 2)], &[], &[]]),
    choice((2, 3), 3, [&[(1, 0), (1, 1), (2, 0)], &[], &[], &[]]),
    choice((2, 3), 4, [&[(0, 1)], &[], &[], &[]]),
];
const MEDIUM: &[Choice] = &[
    choice((2, 2), 2, [&[(0, 3), (1, 2), (2, 3), (3, 0), (3, 2), (4, 0)], &[(0, 3), (1, 2), (2, 3), (3, 0), (3, 2), (4, 0)], &[(0, 4), (1, 2), (1, 4), (2, 3), (3, 2), (4, 1)], &[(1, 4), (2, 3), (3, 2), (4, 1)]]),
    choice((2, 2), 3, [&[(0, 4), (0, 5), (1, 4), (3, 3), (4, 2), (5, 0)], &[(0, 4), (0, 5), (1, 4), (2, 4), (3, 3), (4, 2)], &[(0, 4), (0, 5), (1, 4), (2, 4), (4, 2)], &[(4, 2)]]),
    choice((2, 2), 4, [&[(0, 5), (1, 4), (2, 4), (3, 3), (4, 2), (5, 0)], &[(0, 5), (1, 4), (2, 4), (4, 2)], &[], &[]]),
    choice((1, 2), 2, [&[(0, 5), (0, 6), (3, 4), (4, 3), (6, 0), (6, 1)], &[(0, 5), (0, 6), (3, 4), (4, 3), (5, 2), (6, 0)], &[(1, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 1)], &[(2, 5)]]),
    choice((1, 2), 3, [&[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(0, 6), (1, 6), (2, 5), (3, 4), (4, 3), (5, 2)], &[(1, 6), (2, 5), (3, 4), (5, 2)], &[]]),
    choice((1, 2), 4, [&[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(0, 6), (2, 5), (4, 3)], &[], &[]]),
    choice((2, 1), 2, [&[(0, 5), (0, 6), (1, 5), (3, 4), (4, 3), (6, 0)], &[(0, 5), (0, 6), (1, 5), (3, 4), (4, 3), (6, 0)], &[(1, 5), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(2, 5), (3, 4), (4, 3), (5, 2), (6, 0)]]),
    choice((2, 1), 3, [&[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(3, 4), (4, 3), (5, 2), (6, 1)], &[]]),
    choice((2, 1), 4, [&[(0, 6), (2, 5), (3, 4), (4, 3), (6, 0), (6, 1)], &[(1, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 1)], &[(5, 2)], &[]]),
    choice((1, 3), 3, [&[(0, 5), (1, 5), (2, 4), (4, 2), (5, 1), (6, 0)], &[(1, 5), (2, 4), (4, 2), (4, 3), (5, 1), (6, 0)], &[(2, 4), (4, 2), (5, 1)], &[]]),
    choice((1, 3), 4, [&[(0, 5), (1, 5), (2, 4), (3, 3), (4, 2), (5, 1)], &[(2, 4), (3, 3), (4, 2), (5, 1)], &[], &[]]),
    choice((2, 3), 3, [&[(0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (2, 1)], &[(0, 1), (0, 2), (0, 3), (1, 1), (2, 0), (3, 0)], &[(0, 2), (0, 3), (0, 4), (1, 1), (4, 0)], &[]]),
    choice((2, 3), 4, [&[(0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (3, 0)], &[(0, 2), (0, 3), (1, 1), (1, 2), (2, 1), (2, 2)], &[], &[]]),
];
const LARGE: &[Choice] = &[
    choice((2, 2), 2, [&[(0, 7), (1, 7), (2, 6), (2, 7), (6, 2), (7, 1)], &[(0, 7), (1, 7), (2, 6), (6, 2), (7, 1)], &[(0, 7), (1, 7), (2, 6), (6, 2), (7, 1)], &[(2, 6), (6, 2)]]),
    choice((2, 2), 3, [&[(1, 7), (2, 7), (4, 5), (5, 4), (7, 1), (7, 2)], &[(1, 7), (3, 6), (4, 5), (5, 4), (6, 3), (7, 1)], &[], &[]]),
    choice((2, 2), 4, [&[(1, 7), (7, 1)], &[(1, 7), (7, 1)], &[], &[]]),
    choice((1, 2), 2, [&[(0, 9), (4, 6), (6, 4), (7, 3), (8, 1), (8, 2)], &[(0, 9), (4, 6), (6, 4), (7, 3), (8, 1), (8, 2)], &[(3, 7), (4, 6), (5, 5), (6, 4), (8, 1), (8, 2)], &[(4, 6), (6, 4)]]),
    choice((1, 2), 3, [&[(0, 9), (4, 6), (5, 5), (6, 4), (7, 3), (8, 2)], &[(3, 7), (4, 6), (5, 5), (6, 4), (7, 3), (8, 2)], &[(2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (7, 3)], &[(4, 6), (5, 5)]]),
    choice((1, 2), 4, [&[(8, 1)], &[(8, 1)], &[], &[]]),
    choice((2, 1), 2, [&[(2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (9, 0)], &[(2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (9, 0)], &[(2, 8), (4, 6), (5, 5), (6, 4), (7, 3)], &[(4, 6), (6, 4)]]),
    choice((2, 1), 3, [&[(2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (9, 0)], &[(2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (7, 3)], &[(3, 7), (4, 6), (5, 5), (6, 4), (8, 2)], &[(5, 5), (6, 4)]]),
    choice((2, 1), 4, [&[(1, 8)], &[(1, 8)], &[], &[]]),
    choice((1, 3), 3, [&[(2, 7), (3, 6), (5, 4), (6, 3), (7, 2), (8, 1)], &[(2, 7), (3, 6), (6, 3), (7, 2), (8, 1)], &[(6, 3), (7, 2), (8, 1)], &[]]),
    choice((1, 3), 4, [&[(2, 7), (3, 6), (4, 5), (5, 4), (6, 3), (7, 2)], &[(2, 7), (4, 5), (5, 4), (6, 3), (7, 2), (8, 1)], &[(2, 7), (4, 5), (5, 4), (6, 3), (7, 2)], &[]]),
    choice((2, 3), 3, [&[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 0)], &[(2, 5), (3, 4), (4, 3), (5, 2), (6, 0), (6, 1)], &[(5, 2), (6, 1)]]),
    choice((2, 3), 4, [&[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 1)], &[(0, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 1)], &[(3, 4), (4, 3), (5, 2)], &[]]),
];

/// The most layouts to look through. This keeps hints quick too, since a hint may have to look
/// through as many. Trays with more small blocks or empty squares go over it.
pub const LIMIT: usize = 250_000;

/// A tray filled at random. `None` if the blocks keep not fitting.
pub fn fill(tray: Tray, mix: Mix, rng: &mut Rng) -> Option<Layout> {
    'again: for _ in 0..200 {
        let mut blocks = Vec::new();
        let mut free: Vec<usize> = (0..tray.squares()).collect();
        let (mut tall, mut wide) = (mix.tall, mix.wide);
        let mut kind = Kind::Main;
        loop {
            let fits = |&at: &usize| tray.covers(kind, at).is_some_and(|mut c| c.all(|c| free.contains(&c)));
            let places: Vec<usize> = (0..tray.squares()).filter(fits).collect();
            if places.is_empty() {
                continue 'again;
            }
            let at = places[rng.below(places.len())];
            blocks.push((kind, at));
            tray.covers(kind, at)?.for_each(|c| free.retain(|&f| f != c));
            if tall + wide == 0 {
                break;
            }
            // In any order, so neither kind gets the best places.
            kind = if rng.below(tall + wide) < tall { Kind::Tall } else { Kind::Wide };
            *(if kind == Kind::Tall { &mut tall } else { &mut wide }) -= 1;
        }
        for _ in 0..mix.empty {
            free.swap_remove(rng.below(free.len()));
        }
        blocks.extend(free.into_iter().map(|at| (Kind::Small, at)));
        return tray.layout(blocks);
    }
    None
}

/// A tray, a board for it, and the fewest moves that takes.
pub fn board(size: Size, level: Level, rng: &mut Rng) -> (Tray, Layout, usize) {
    let choices: Vec<&Choice> = size.choices().iter().filter(|c| c.mixes(level).len() > 0).collect();
    // The shape first, so that each comes up as often, however many ways there are to have it.
    let mut shapes: Vec<_> = choices.iter().map(|c| c.main).collect();
    shapes.dedup();
    let main = shapes[rng.below(shapes.len())];
    let choices: Vec<_> = choices.into_iter().filter(|c| c.main == main).collect();
    let choice = choices[rng.below(choices.len())];
    let (low, high) = level.moves();
    loop {
        let mix = choice.mixes(level).nth(rng.below(choice.mixes(level).len())).expect("it's one of them");
        let (across, _) = size.squares();
        let tray = Tray::new(size.squares(), main, rng.below(across - main.0 + 1)).expect("it fits");
        let Some(reach) = fill(tray, mix, rng).and_then(|from| Reach::new(tray, from, LIMIT)) else { continue };
        if reach.most() < low || reach.len() < level.least() {
            continue;
        }
        // Most layouts are at one end, so choose the number of moves first.
        let moves = low + rng.below(high.min(reach.most()) - low + 1);
        let taking = reach.taking(moves);
        return (tray, taking[rng.below(taking.len())], moves);
    }
}
