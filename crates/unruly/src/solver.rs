//! Solves the way a person would, easiest reasons first, and never guesses.
//! Every step fills a square from the colors on the board alone, so nothing
//! ever has to be noted down, even with three colors.

use crate::rules::{narrow, Rules, EMPTY};

/// Easiest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Reason {
    /// Its neighbors rule out every other color.
    Neighbors = 0,
    /// Its lines have all they can of the other colors, or its neighbors rule those out.
    Full = 1,
    /// A line needs this color in every square that can still take it.
    Needed = 2,
    /// Any other color would make a line the same as a finished one.
    Twin = 3,
    /// With one of some color left to place in a line, any other color here would
    /// make the line impossible to finish.
    Line = 4,
    /// The same, with two of some color left.
    Far = 5,
}

pub const REASONS: [Reason; 6] =
    [Reason::Neighbors, Reason::Full, Reason::Needed, Reason::Twin, Reason::Line, Reason::Far];

/// The hardest reason a puzzle needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// Neighbors and counting.
    Easy = 0,
    /// Whole lines with one of a color left, or that would match another.
    Medium = 1,
    /// Whole lines with two of a color left.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
    fn hardest(self) -> Reason {
        match self {
            Level::Easy => Reason::Needed,
            Level::Medium => Reason::Line,
            Level::Hard => Reason::Far,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub cell: usize,
    pub color: u8,
    pub reason: Reason,
    /// The line it comes from, if it's just one.
    pub line: Option<usize>,
}

pub struct Solver<'a> {
    rules: &'a Rules,
    /// Rows, then columns.
    lines: Vec<Vec<usize>>,
}

impl<'a> Solver<'a> {
    pub fn new(rules: &'a Rules) -> Self {
        Solver { rules, lines: (0..rules.lines()).map(|l| rules.line(l)).collect() }
    }

    /// The colors that wouldn't make too long a run with the squares around `cell`.
    fn beside(&self, board: &[u8], cell: usize) -> u8 {
        (1..=self.rules.colors as u8)
            .filter(|&color| self.blockers(board, cell, color).is_empty())
            .fold(0, |set, color| set | 1 << (color - 1))
    }

    /// The squares that would make too long a run with `cell` in this color.
    fn blockers(&self, board: &[u8], cell: usize, color: u8) -> Vec<usize> {
        let mut out = Vec::new();
        for (line, at) in self.rules.through(cell).into_iter().zip([cell % self.rules.w, cell / self.rules.w]) {
            let line = &self.lines[line];
            let same = |c: &&usize| board[**c] == color;
            let behind = line[..at].iter().rev().take_while(same);
            let ahead = line[at + 1..].iter().take_while(same);
            if behind.clone().count() + ahead.clone().count() >= self.rules.run() {
                out.extend(behind.chain(ahead));
            }
        }
        out
    }

    fn left(&self, board: &[u8], line: usize, color: u8) -> usize {
        self.rules.quota(line).saturating_sub(self.lines[line].iter().filter(|&&c| board[c] == color).count())
    }

    /// The colors a line still needs.
    fn wanted(&self, board: &[u8], line: usize) -> u8 {
        (1..=self.rules.colors as u8).filter(|&c| self.left(board, line, c) > 0).fold(0, |s, c| s | 1 << (c - 1))
    }

    /// Every square that follows for this reason.
    pub fn steps(&self, board: &[u8], reason: Reason) -> Vec<Step> {
        let empty = |c: &usize| board[*c] == EMPTY;
        let one = |set: u8| (set.count_ones() == 1).then(|| set.trailing_zeros() as u8 + 1);
        let mut out = Vec::new();
        if reason == Reason::Neighbors {
            for cell in (0..board.len()).filter(empty) {
                if let Some(color) = one(self.beside(board, cell)) {
                    out.push(Step { cell, color, reason, line: None });
                }
            }
            return out;
        }
        let wanted: Vec<u8> = (0..self.lines.len()).map(|l| self.wanted(board, l)).collect();
        let sets: Vec<u8> = (0..board.len())
            .map(|c| {
                if board[c] != EMPTY {
                    return 1 << (board[c] - 1);
                }
                let [row, column] = self.rules.through(c);
                self.beside(board, c) & wanted[row] & wanted[column]
            })
            .collect();
        if reason == Reason::Full {
            for cell in (0..board.len()).filter(empty) {
                if let Some(color) = one(sets[cell]) {
                    let line = self.rules.through(cell).into_iter().find(|&l| wanted[l] == sets[cell]);
                    out.push(Step { cell, color, reason, line });
                }
            }
            return out;
        }
        for (l, line) in self.lines.iter().enumerate() {
            let open: Vec<usize> = line.iter().copied().filter(empty).collect();
            if open.is_empty() {
                continue;
            }
            match reason {
                Reason::Needed => {
                    for color in 1..=self.rules.colors as u8 {
                        let left = self.left(board, l, color);
                        let places: Vec<usize> = open.iter().copied().filter(|&c| sets[c] & (1 << (color - 1)) != 0).collect();
                        if left > 0 && places.len() == left {
                            out.extend(places.into_iter().map(|cell| Step { cell, color, reason, line: Some(l) }));
                        }
                    }
                }
                Reason::Twin if self.rules.unique && open.len() == 2 => {
                    for other in self.siblings(l).filter(|&m| self.nearly(board, l, m)) {
                        // Only the other way around is left.
                        let place = |c: usize| line.iter().position(|&x| x == c).unwrap_or(0);
                        let theirs = |c: usize| board[self.lines[other][place(c)]];
                        for (cell, color) in [(open[0], theirs(open[1])), (open[1], theirs(open[0]))] {
                            out.push(Step { cell, color, reason, line: Some(l) });
                        }
                    }
                }
                Reason::Line | Reason::Far => {
                    let few = if reason == Reason::Line { 1 } else { 2 };
                    if !(1..=self.rules.colors as u8).any(|c| self.left(board, l, c) == few) {
                        continue;
                    }
                    let here: Vec<u8> = line.iter().map(|&c| sets[c]).collect();
                    let can = narrow(&here, self.rules.colors, self.rules.run(), self.rules.quota(l));
                    for (&cell, &set) in line.iter().zip(&can).filter(|(c, _)| empty(c)) {
                        if let Some(color) = one(set) {
                            out.push(Step { cell, color, reason, line: Some(l) });
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The easiest step from here. Where several are as easy, the one in the fullest line.
    pub fn next(&self, board: &[u8]) -> Option<Step> {
        let open = |l: usize| self.lines[l].iter().filter(|&&c| board[c] == EMPTY).count();
        REASONS.into_iter().find_map(|reason| {
            self.steps(board, reason).into_iter().min_by_key(|s| match s.line {
                Some(l) => open(l),
                None => self.rules.through(s.cell).into_iter().map(open).min().unwrap_or(0),
            })
        })
    }

    /// The filled squares a step follows from.
    pub fn support(&self, board: &[u8], step: &Step) -> Vec<usize> {
        let filled = |l: usize| self.lines[l].iter().copied().filter(|&c| board[c] != EMPTY);
        let mut out: Vec<usize> = match (step.reason, step.line) {
            (Reason::Twin, Some(l)) => {
                let twin = self.siblings(l).find(|&m| self.nearly(board, l, m));
                filled(l).chain(twin.into_iter().flat_map(filled)).collect()
            }
            (Reason::Needed | Reason::Line | Reason::Far, Some(l)) => filled(l).collect(),
            _ => (1..=self.rules.colors as u8)
                .filter(|&other| other != step.color)
                .flat_map(|other| {
                    let beside = self.blockers(board, step.cell, other);
                    if !beside.is_empty() {
                        return beside;
                    }
                    let full = self.rules.through(step.cell).into_iter().find(|&l| self.left(board, l, other) == 0);
                    full.into_iter().flat_map(filled).filter(|&c| board[c] == other).collect()
                })
                .collect(),
        };
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The other lines going the same way.
    fn siblings(&self, line: usize) -> impl Iterator<Item = usize> + use<> {
        let all = if line < self.rules.h { 0..self.rules.h } else { self.rules.h..self.lines.len() };
        all.filter(move |&l| l != line)
    }

    /// `line` matches `other`, which is finished, everywhere it's filled in.
    fn nearly(&self, board: &[u8], line: usize, other: usize) -> bool {
        self.lines[line].iter().zip(&self.lines[other]).all(|(&a, &b)| board[b] != EMPTY && (board[a] == EMPTY || board[a] == board[b]))
    }

    /// Fill in all that follows at this level. Returns whether that's everything.
    pub fn solve(&self, board: &mut [u8], level: Level) -> bool {
        while board.contains(&EMPTY) {
            let reasons = REASONS.into_iter().filter(|&r| r <= level.hardest());
            let Some(steps) = reasons.map(|r| self.steps(board, r)).find(|s| !s.is_empty()) else {
                return false;
            };
            for s in steps {
                board[s.cell] = s.color;
            }
        }
        true
    }

    /// The easiest level that finishes the board. `None` if none does.
    pub fn level(&self, board: &[u8]) -> Option<Level> {
        LEVELS.into_iter().find(|&level| self.solve(&mut board.to_vec(), level))
    }
}
