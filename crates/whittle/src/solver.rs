//! Solves the way a person would, easiest reasons first, and never guesses.
//! Every step comes from one row or column alone.

use crate::grid::{Grid, KEEP, OPEN, OUT};

/// Easiest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Reason {
    /// The numbers staying already make the total, or it takes all that are left.
    Done = 0,
    /// One number is more than the line still needs, or more than it can lose.
    Big = 1,
    /// Every combination that makes the total agrees, with few numbers undecided.
    Few = 2,
    /// The same, with a few more of them.
    Many = 3,
}

pub const REASONS: [Reason; 4] = [Reason::Done, Reason::Big, Reason::Few, Reason::Many];

/// The most undecided numbers in a line for `Reason::Few`, and for `Reason::Many`.
/// Weighing up more than that isn't something to ask of a person.
pub const FEW: usize = 4;
pub const MANY: usize = 6;

/// The hardest reason a puzzle needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// One number against its total.
    Easy = 0,
    /// Combinations of a few numbers.
    Medium = 1,
    /// Combinations of a few more.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
}

impl Reason {
    pub fn level(self) -> Level {
        match self {
            Reason::Done | Reason::Big => Level::Easy,
            Reason::Few => Level::Medium,
            Reason::Many => Level::Hard,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// More than one only when the rest of a line goes the same way.
    pub cells: Vec<usize>,
    /// `OUT` or `KEEP`.
    pub mark: u8,
    pub reason: Reason,
    pub line: usize,
}

pub struct Solver<'a> {
    grid: &'a Grid,
}

impl<'a> Solver<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        Solver { grid }
    }

    fn open(&self, marks: &[u8], line: usize) -> Vec<usize> {
        self.grid.line(line).filter(|&c| marks[c] == OPEN).collect()
    }

    /// Every step in one line that follows for reasons of this level. There are
    /// none if the line can no longer make its total.
    fn steps(&self, marks: &[u8], line: usize, level: Level) -> Vec<Step> {
        let open = self.open(marks, line);
        let (total, kept, remaining) = (self.grid.totals[line], self.grid.kept(marks, line), self.grid.remaining(marks, line));
        if open.is_empty() || kept > total || remaining < total {
            return Vec::new();
        }
        // What the line still has to gain, and what it still has to lose.
        let (gain, lose) = (total - kept, remaining - total);
        let step = |cells: Vec<usize>, mark, reason| Step { cells, mark, reason, line };
        let number = |c: usize| self.grid.numbers[c] as u32;
        if level == Level::Easy {
            if gain == 0 || lose == 0 {
                return vec![step(open, if gain == 0 { OUT } else { KEEP }, Reason::Done)];
            }
            let big = |c: usize| match number(c) {
                n if n > gain => Some(OUT),
                n if n > lose => Some(KEEP),
                _ => None,
            };
            return open.iter().filter_map(|&c| Some(step(vec![c], big(c)?, Reason::Big))).collect();
        }
        let reason = if open.len() <= FEW { Reason::Few } else { Reason::Many };
        if reason.level() != level || open.len() > MANY {
            return Vec::new();
        }
        // Try every combination of the undecided numbers. There are at most 64.
        let (mut always, mut ever) = (usize::MAX, 0);
        for set in 0..1usize << open.len() {
            let chosen = open.iter().enumerate().filter(|(i, _)| set >> i & 1 == 1);
            if chosen.map(|(_, &c)| number(c)).sum::<u32>() == gain {
                always &= set;
                ever |= set;
            }
        }
        let same = |i: usize| match (always >> i & 1, ever >> i & 1) {
            (1, 1) => Some(KEEP),
            (0, 0) => Some(OUT),
            _ => None,
        };
        open.iter().enumerate().filter_map(|(i, &c)| Some(step(vec![c], same(i)?, reason))).collect()
    }

    fn all(&self, marks: &[u8], level: Level) -> impl Iterator<Item = Step> {
        (0..self.grid.totals.len()).flat_map(move |l| self.steps(marks, l, level))
    }

    /// The easiest step from here. At each level, crossing out comes before
    /// keeping: a player might never mark what stays, and shouldn't be sent
    /// through every finished line. Then the line with the fewest left to decide.
    pub fn next(&self, marks: &[u8]) -> Option<Step> {
        LEVELS.into_iter().find_map(|level| {
            self.all(marks, level).min_by_key(|s| (s.mark == KEEP, s.reason, self.open(marks, s.line).len()))
        })
    }

    /// Mark all that follows at this level. Returns whether that's everything.
    pub fn solve(&self, marks: &mut [u8], level: Level) -> bool {
        while marks.contains(&OPEN) {
            let levels = LEVELS.into_iter().filter(|&l| l <= level);
            let Some(steps) = levels.map(|l| self.all(marks, l).collect::<Vec<_>>()).find(|s| !s.is_empty()) else {
                return false;
            };
            for s in steps {
                s.cells.iter().for_each(|&c| marks[c] = s.mark);
            }
        }
        true
    }

    /// The easiest level that finishes the puzzle. `None` if none does.
    pub fn level(&self) -> Option<Level> {
        LEVELS.into_iter().find(|&level| self.solve(&mut vec![OPEN; self.grid.numbers.len()], level))
    }
}
