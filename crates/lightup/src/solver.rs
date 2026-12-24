//! Solves the way a person would, easiest reasons first, and never guesses.
//!
//! Everything comes from two questions. Can a number still get the bulbs it
//! needs, and can a dark square still be lit? A square is free if it could still
//! have a bulb: it's empty, dark, and not marked.

use crate::grid::{Grid, Set};

/// What an open square holds.
pub const EMPTY: u8 = 0;
pub const BULB: u8 = 1;
/// Marked as having no bulb.
pub const MARK: u8 = 2;

/// Easiest first. Those that place bulbs come before those that only rule squares
/// out, so that a hint doesn't ask for a mark while there's a bulb to place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Reason {
    /// A number needs every free square it touches.
    Needed = 0,
    /// Only one free square can light a dark one.
    Only = 1,
    /// A number has all its bulbs.
    Full = 2,
    /// The light from a bulb here would leave a number short, or a square dark.
    Blocks = 3,
    /// A bulb here would finish a number. The rest of that number's squares would
    /// then have none, which would leave another short, or a square dark.
    Chain = 4,
    /// Two numbers, or a number and a dark square, share some of their squares.
    Shared = 5,
}

pub const REASONS: [Reason; 6] =
    [Reason::Needed, Reason::Only, Reason::Full, Reason::Blocks, Reason::Chain, Reason::Shared];

/// The hardest reason a puzzle needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// One number or one dark square at a time.
    Easy = 0,
    /// Also what the light from a bulb would rule out.
    Medium = 1,
    /// Also numbers that work together.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
    fn hardest(self) -> Reason {
        match self {
            Level::Easy => Reason::Full,
            Level::Medium => Reason::Blocks,
            Level::Hard => Reason::Shared,
        }
    }
}

/// Squares that follow together, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub squares: Vec<usize>,
    /// `BULB` or `MARK`, for all of them.
    pub what: u8,
    pub reason: Reason,
    /// The numbers it follows from. For `Chain`, those the bulb would finish come first.
    pub numbers: Vec<usize>,
    /// The square it follows from having to be lit.
    pub dark: Option<usize>,
}

/// How a board stands.
#[derive(Clone, Copy, Debug)]
struct View {
    bulbs: Set,
    free: Set,
    dark: Set,
}

enum Fault {
    Short(usize),
    Dark(usize),
}

pub struct Solver<'a> {
    grid: &'a Grid,
    numbers: Vec<(usize, usize)>,
}

impl<'a> Solver<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        Solver { grid, numbers: grid.numbers().collect() }
    }

    fn view(&self, board: &[u8]) -> View {
        let all = |what: u8| -> Set { self.grid.open.iter().filter(|&c| board[c] == what).collect() };
        let bulbs = all(BULB);
        let dark = self.grid.open - self.grid.lit(bulbs);
        View { bulbs, dark, free: dark - all(MARK) }
    }

    /// How many more bulbs a number needs.
    fn needs(&self, v: &View, (wall, n): (usize, usize)) -> usize {
        n.saturating_sub((self.grid.sides[wall] & v.bulbs).len())
    }

    /// The first number that can't get its bulbs, or square that can't be lit.
    fn fault(&self, v: &View) -> Option<Fault> {
        let short = self.numbers.iter().find(|&&n| (self.grid.sides[n.0] & v.free).len() < self.needs(v, n));
        if let Some(&(wall, _)) = short {
            return Some(Fault::Short(wall));
        }
        v.dark.iter().find(|&c| (self.grid.reach[c] & v.free).is_empty()).map(Fault::Dark)
    }

    /// The board with one more bulb.
    fn with(&self, v: &View, bulb: usize) -> View {
        let lit = self.grid.reach[bulb];
        View { bulbs: v.bulbs | [bulb].into_iter().collect(), free: v.free - lit, dark: v.dark - lit }
    }

    /// Everything that follows for this reason.
    fn steps(&self, v: &View, reason: Reason) -> Vec<Step> {
        let step = |squares: Set, what: u8, numbers: Vec<usize>, dark: Option<usize>| Step {
            squares: squares.iter().collect(),
            what,
            reason,
            numbers,
            dark,
        };
        let ruled_out = |c: usize, mut numbers: Vec<usize>, fault: Fault| {
            let dark = match fault {
                Fault::Short(wall) => {
                    numbers.push(wall);
                    None
                }
                Fault::Dark(square) => Some(square),
            };
            step([c].into_iter().collect(), MARK, numbers, dark)
        };
        // The free squares around each number that has any, and how many need bulbs.
        let around = self.numbers.iter().map(|&n| (n.0, self.grid.sides[n.0] & v.free, self.needs(v, n)));
        let around = around.filter(|(_, free, _)| !free.is_empty());
        let mut out = Vec::new();
        match reason {
            Reason::Needed => {
                out.extend(around.filter(|(_, free, n)| free.len() == *n).map(|(wall, free, _)| step(free, BULB, vec![wall], None)));
            }
            Reason::Only => {
                let ways = v.dark.iter().map(|c| (c, self.grid.reach[c] & v.free));
                out.extend(ways.filter(|(_, ways)| ways.len() == 1).map(|(c, ways)| step(ways, BULB, vec![], Some(c))));
            }
            Reason::Full => {
                out.extend(around.filter(|&(_, _, n)| n == 0).map(|(wall, free, _)| step(free, MARK, vec![wall], None)));
            }
            Reason::Blocks => {
                out.extend(v.free.iter().filter_map(|c| Some(ruled_out(c, vec![], self.fault(&self.with(v, c))?))));
            }
            Reason::Chain => {
                let around: Vec<_> = around.filter(|&(_, _, n)| n == 1).collect();
                for c in v.free.iter() {
                    // It can finish several. One at a time makes for a simpler reason.
                    let finishes: Vec<usize> = around.iter().filter(|(_, free, _)| free.contains(c)).map(|&(wall, ..)| wall).collect();
                    let mut groups: Vec<Vec<usize>> = finishes.iter().map(|&wall| vec![wall]).collect();
                    if finishes.len() > 1 {
                        groups.push(finishes);
                    }
                    out.extend(groups.into_iter().find_map(|walls| {
                        let mut then = self.with(v, c);
                        walls.iter().for_each(|&wall| then.free = then.free - self.grid.sides[wall]);
                        let fault = self.fault(&then)?;
                        Some(ruled_out(c, walls, fault))
                    }));
                }
            }
            Reason::Shared => {
                let around: Vec<_> = around.collect();
                for (i, &(wall, a, need)) in around.iter().enumerate() {
                    // The other's squares, the fewest and most bulbs they have, and what it is.
                    let others = around[i + 1..].iter().map(|&(other, b, n)| (b, n, n, vec![wall, other], None));
                    let squares = v.dark.iter().map(|c| (self.grid.reach[c] & v.free, 1, usize::MAX, vec![wall], Some(c)));
                    for (b, least, most, numbers, dark) in others.chain(squares) {
                        let both = a & b;
                        if both.is_empty() {
                            continue;
                        }
                        // The fewest and most bulbs in the squares they share.
                        let low = need.saturating_sub((a - b).len()).max(least.saturating_sub((b - a).len()));
                        let high = need.min(most).min(both.len());
                        let parts = [
                            (both, low, high),
                            (a - b, need.saturating_sub(high), need.saturating_sub(low)),
                            (b - a, least.saturating_sub(high), most.saturating_sub(low)),
                        ];
                        for (part, low, high) in parts.into_iter().filter(|(part, ..)| !part.is_empty()) {
                            if high == 0 {
                                out.push(step(part, MARK, numbers.clone(), dark));
                            } else if low >= part.len() {
                                out.push(step(part, BULB, numbers.clone(), dark));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The easiest step from here. Where several are as easy, one that follows from the
    /// fewest things.
    pub fn next(&self, board: &[u8]) -> Option<Step> {
        let v = self.view(board);
        REASONS.into_iter().find_map(|reason| self.steps(&v, reason).into_iter().min_by_key(|s| s.numbers.len()))
    }

    /// The bulbs, if this level is enough to find them all from an empty board.
    pub fn solve(&self, level: Level) -> Option<Set> {
        let mut v = View { bulbs: Set::default(), free: self.grid.open, dark: self.grid.open };
        while !v.free.is_empty() {
            let reasons = REASONS.into_iter().filter(|&r| r <= level.hardest());
            for Step { squares, what, .. } in reasons.map(|r| self.steps(&v, r)).find(|s| !s.is_empty())? {
                if what == BULB {
                    squares.into_iter().for_each(|c| v = self.with(&v, c));
                } else {
                    v.free = v.free - squares.into_iter().collect();
                }
            }
        }
        self.grid.finished(v.bulbs).then_some(v.bulbs)
    }

    /// The easiest level that finishes the board, and its bulbs. `None` if none does.
    pub fn level(&self) -> Option<(Level, Set)> {
        LEVELS.into_iter().find_map(|level| Some((level, self.solve(level)?)))
    }
}
