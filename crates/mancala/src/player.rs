//! The computer player. It tries every move, and every reply, for so many moves ahead, and picks
//! the one that leaves it with the most stones. Nothing is hidden in Mancala, so it sees only what
//! you do.

use crate::board::{Board, PITS, across, hollow, store};
use dally_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// Sees only the move it's making, and sometimes doesn't look.
    Easy,
    Medium,
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

    pub fn from_u8(n: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&l| l as u8 == n)
    }
    /// How many moves ahead it looks. Going again is another move.
    fn ahead(self) -> u32 {
        match self {
            Level::Easy => 1,
            Level::Medium => 2,
            Level::Hard => 10,
        }
    }
    /// It plays any pit at all once in this many moves.
    fn careless(self) -> Option<usize> {
        (self == Level::Easy).then_some(2)
    }
}

/// What's good about a move, for a hint to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It ends in the store.
    Again,
    /// It captures this many stones.
    Capture(u8),
    /// The other side could have captured this many on its next move, and now it can't.
    Save(u8),
    /// It's only better further ahead.
    Ahead,
}

/// More than any lead, so winning matters more than by how much.
const WON: i32 = 100;
/// More than anything `lead` can say. Unlike the largest number there is, it can be negated either way.
const LIMIT: i32 = 1000;

/// How far ahead `side` is.
fn lead(board: &Board, side: usize) -> i32 {
    let [mine, theirs] = [side, 1 - side].map(|s| i32::from(board.stored(s)));
    let half = board.total() as i32 / 2;
    mine - theirs + WON * (i32::from(mine > half) - i32::from(theirs > half))
}

/// The pits that can be sown from, nearest the store first, since those are the likeliest to go again.
fn pits(board: &Board, side: usize) -> impl Iterator<Item = usize> + use<> {
    let board = *board;
    (0..PITS).rev().filter(move |&pit| board.stones(side, pit) > 0)
}

/// How far ahead `side`, whose turn it is, comes out if both play their best for `ahead` moves.
/// Anything outside `low..high` only has to be on the right side of it.
fn outlook(board: &Board, side: usize, ahead: u32, mut low: i32, high: i32) -> i32 {
    if ahead == 0 || board.over() {
        return lead(board, side);
    }
    let mut best = -LIMIT;
    for pit in pits(board, side) {
        best = best.max(after(board, side, pit, ahead, low, high));
        low = low.max(best);
        if low >= high {
            break;
        }
    }
    best
}

/// The same, once `side` has sown from `pit`.
fn after(board: &Board, side: usize, pit: usize, ahead: u32, low: i32, high: i32) -> i32 {
    let mut next = *board;
    let again = next.sow(side, pit).is_some_and(|s| s.again);
    if again { outlook(&next, side, ahead - 1, low, high) } else { -outlook(&next, 1 - side, ahead - 1, -high, -low) }
}

/// The pit to sow from. Moves that look equally good are picked between at random. There has to be one.
pub fn choose(board: &Board, side: usize, level: Level, rng: &mut Rng) -> usize {
    let open: Vec<usize> = pits(board, side).collect();
    if level.careless().is_some_and(|n| rng.below(n) == 0) {
        return open[rng.below(open.len())];
    }
    best(board, side, level.ahead(), rng)
}

/// The best pit, looking so many moves ahead.
pub fn best(board: &Board, side: usize, ahead: u32, rng: &mut Rng) -> usize {
    let mut best = -LIMIT;
    let mut equal = Vec::new();
    for pit in pits(board, side) {
        // One lower, to tell a move that's just as good from one that's worse.
        let value = after(board, side, pit, ahead, best - 1, LIMIT);
        if value > best {
            best = value;
            equal.clear();
        }
        if value == best {
            equal.push(pit);
        }
    }
    equal[rng.below(equal.len())]
}

/// The pits of `side` that the other side could capture from on its next move, and what's in them.
fn threatened(board: &Board, side: usize) -> impl Iterator<Item = (usize, u8)> + use<> {
    let (board, other) = (*board, 1 - side);
    (0..PITS).filter_map(move |pit| {
        let sown = board.clone().sow(other, pit).filter(|s| s.captured > 0)?;
        Some((across(sown.last), sown.captured - 1))
    })
}

pub fn why(board: &Board, side: usize, pit: usize) -> Why {
    let mut next = *board;
    let Some(sown) = next.sow(side, pit) else { return Why::Ahead };
    if sown.last == store(side) {
        return Why::Again;
    }
    if sown.captured > 0 {
        return Why::Capture(sown.captured);
    }
    // Only worth saying if what it could still take is less.
    let worst = threatened(&next, side).map(|(_, n)| n).max().unwrap_or(0);
    let saved = threatened(board, side).filter(|&(h, n)| n > worst && h >= hollow(side, 0)).map(|(_, n)| n).max();
    saved.filter(|&n| n > 1).map_or(Why::Ahead, Why::Save)
}
