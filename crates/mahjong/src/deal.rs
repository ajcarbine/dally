//! Which faces there are, and dealing them so the board can be cleared.

use crate::stack::{Pair, Stack, Tiles};
use dally_rng::Rng;

/// Faces: nine each of characters, dots, and bamboo, then four winds, three
/// dragons, four flowers, and four seasons.
pub const FACES: u8 = 42;
const FLOWERS: u8 = 34;
const SEASONS: u8 = 38;

/// Faces that match each other. Any two flowers do, and any two seasons.
pub const KINDS: usize = 36;

pub fn kind(face: u8) -> usize {
    match face {
        SEASONS.. => 35,
        FLOWERS.. => 34,
        _ => face as usize,
    }
}

/// How many kinds have four tiles, where there's a choice of which to pair.
/// The rest have two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// None, so the board can't get stuck.
    Easy,
    /// Some.
    Medium,
    /// As many as there are tiles for, as in a full set.
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

    pub fn from_u8(n: u8) -> Option<Self> {
        Self::ALL.get(n as usize).copied()
    }

    /// The easiest there are enough kinds for.
    pub fn lowest(tiles: usize) -> Self {
        match tiles {
            0..=72 => Level::Easy,
            73..=108 => Level::Medium,
            _ => Level::Hard,
        }
    }

    /// How many kinds have four tiles, on a board of this many pairs.
    fn fours(self, pairs: usize) -> usize {
        match self {
            Level::Easy => 0,
            Level::Medium => (pairs / 6).max(pairs.saturating_sub(KINDS)),
            Level::Hard => pairs / 2,
        }
    }
}

fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below(i + 1));
    }
}

/// Deal the stack, at `Level::lowest` or above. Returns each tile's face, and
/// a way to clear them all.
pub fn deal(stack: &Stack, level: Level, rng: &mut Rng) -> (Vec<u8>, Vec<Pair>) {
    let n = stack.spots().len();
    // Take it apart with the tiles face down. Putting them back in the
    // opposite order, a pair at a time, is what makes it a board that clears.
    let order = loop {
        if let Some(order) = take_apart(stack, rng) {
            break order;
        }
    };
    let mut faces = vec![0; n];
    for (pair, two) in order.iter().zip(face_pairs(level, n / 2, rng)) {
        for (i, face) in pair.tiles().into_iter().zip(two) {
            faces[i] = face;
        }
    }
    (faces, order)
}

/// Take free tiles away two at a time. `None` if that comes to a dead end.
fn take_apart(stack: &Stack, rng: &mut Rng) -> Option<Vec<Pair>> {
    let mut left = Tiles::all(stack.spots().len());
    let mut order = Vec::new();
    while !left.is_empty() {
        let mut free: Vec<usize> = stack.free_tiles(&left).iter().collect();
        if free.len() < 2 {
            return None;
        }
        shuffle(&mut free, rng);
        left.remove(free[0]);
        left.remove(free[1]);
        order.push(Pair::new(free[0], free[1]));
    }
    Some(order)
}

/// Faces for this many pairs, in any order.
fn face_pairs(level: Level, pairs: usize, rng: &mut Rng) -> Vec<[u8; 2]> {
    let fours = level.fours(pairs);
    let mut kinds: Vec<u8> = (0..KINDS as u8).collect();
    shuffle(&mut kinds, rng);
    let mut out = Vec::with_capacity(pairs);
    for (n, k) in kinds.into_iter().take(pairs - fours).enumerate() {
        // Flowers and seasons have one tile of each face, where there are four.
        let mut four = match k {
            34 => [0, 1, 2, 3].map(|i| FLOWERS + i),
            35 => [0, 1, 2, 3].map(|i| SEASONS + i),
            _ => [k; 4],
        };
        shuffle(&mut four, rng);
        if n < fours {
            out.extend([[four[0], four[1]], [four[2], four[3]]]);
        } else {
            out.push([four[0]; 2]);
        }
    }
    shuffle(&mut out, rng);
    out
}
