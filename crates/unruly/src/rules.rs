//! The shape of a board, and what makes it right.
//!
//! Every line (a row or a column) has the same number of each color. With two
//! colors, no three squares in a line match, as in the original. That rule does
//! little with three colors, since a pair only rules out one of them: boards
//! need over a third of their squares given, and nearly all the rest is
//! counting. So with three, no two squares side by side match. Then a square
//! between two different colors has to be the third, and boards play much like
//! the original.

/// Squares hold 0 for empty, or a color from 1.
pub const EMPTY: u8 = 0;

const SIDES: std::ops::RangeInclusive<usize> = 6..=14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub w: usize,
    pub h: usize,
    /// Two or three.
    pub colors: usize,
    /// No two rows are the same, and no two columns.
    pub unique: bool,
}

impl Rules {
    /// `None` if the colors can't be shared out evenly, or the size is out of range.
    pub fn new(w: usize, h: usize, colors: usize, unique: bool) -> Option<Self> {
        let fits = |side: usize| SIDES.contains(&side) && side.is_multiple_of(colors);
        ((2..=3).contains(&colors) && fits(w) && fits(h)).then_some(Rules { w, h, colors, unique })
    }

    /// The most squares of one color allowed side by side.
    pub fn run(&self) -> usize {
        if self.colors == 2 { 2 } else { 1 }
    }
    pub fn len(&self) -> usize {
        self.w * self.h
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Every color, as a set. Bit 0 is color 1.
    pub fn all(&self) -> u8 {
        (1 << self.colors) - 1
    }
    /// Rows, top to bottom, then columns, left to right.
    pub fn lines(&self) -> usize {
        self.h + self.w
    }
    pub fn line(&self, line: usize) -> Vec<usize> {
        if line < self.h {
            (0..self.w).map(|x| line * self.w + x).collect()
        } else {
            (0..self.h).map(|y| y * self.w + line - self.h).collect()
        }
    }
    /// The row and the column through a square.
    pub fn through(&self, cell: usize) -> [usize; 2] {
        [cell / self.w, self.h + cell % self.w]
    }
    /// How many of each color go in a line.
    pub fn quota(&self, line: usize) -> usize {
        (if line < self.h { self.w } else { self.h }) / self.colors
    }

    /// Runs of one color that are too long, each as its squares.
    pub fn runs(&self, board: &[u8]) -> Vec<Vec<usize>> {
        let mut out = Vec::new();
        for l in 0..self.lines() {
            let line = self.line(l);
            let runs = line.chunk_by(|&a, &b| board[a] == board[b]);
            out.extend(runs.filter(|r| board[r[0]] != EMPTY && r.len() > self.run()).map(<[usize]>::to_vec));
        }
        out
    }

    /// Squares of a color that a line has too many of.
    pub fn extras(&self, board: &[u8]) -> Vec<usize> {
        let mut out = Vec::new();
        for l in 0..self.lines() {
            for color in 1..=self.colors as u8 {
                let same: Vec<usize> = self.line(l).into_iter().filter(|&c| board[c] == color).collect();
                if same.len() > self.quota(l) {
                    out.extend(same);
                }
            }
        }
        out
    }

    /// Pairs of finished lines that are the same. Always empty without `unique`.
    pub fn twins(&self, board: &[u8]) -> Vec<(usize, usize)> {
        if !self.unique {
            return Vec::new();
        }
        let read = |l: usize| self.line(l).iter().map(|&c| board[c]).collect::<Vec<u8>>();
        let lines: Vec<Vec<u8>> = (0..self.lines()).map(read).collect();
        let mut out = Vec::new();
        for b in 0..lines.len() {
            // Only rows with rows, and columns with columns.
            for a in if b < self.h { 0..b } else { self.h..b } {
                if !lines[a].contains(&EMPTY) && lines[a] == lines[b] {
                    out.push((a, b));
                }
            }
        }
        out
    }

    /// Nothing so far breaks a rule. A full board that follows them is finished.
    pub fn follows(&self, board: &[u8]) -> bool {
        self.runs(board).is_empty() && self.extras(board).is_empty() && self.twins(board).is_empty()
    }
}

/// Which colors each square of a line can still be, given what every square
/// could be to begin with. All empty if the line can't be finished.
pub fn narrow(sets: &[u8], colors: usize, run: usize, quota: usize) -> Vec<u8> {
    let mut search = Search { sets, colors, run, quota, memo: vec![0; (sets.len() + 1) << 12], out: vec![0; sets.len()] };
    search.finishes(0, &mut [0; 3], 0, 0);
    search.out
}

struct Search<'a> {
    sets: &'a [u8],
    colors: usize,
    run: usize,
    quota: usize,
    /// 0 not tried, 1 can't finish, 2 can.
    memo: Vec<u8>,
    out: Vec<u8>,
}

impl Search<'_> {
    fn finishes(&mut self, at: usize, used: &mut [usize; 3], last: usize, streak: usize) -> bool {
        if at == self.sets.len() {
            return true;
        }
        // The other color's count follows from these.
        let key = (at << 12) | (used[0] << 8) | (used[1] << 4) | (last << 2) | streak;
        if self.memo[key] != 0 {
            return self.memo[key] == 2;
        }
        let mut any = false;
        for c in 0..self.colors {
            let streak = if last == c + 1 { streak + 1 } else { 1 };
            if self.sets[at] & (1 << c) == 0 || used[c] == self.quota || streak > self.run {
                continue;
            }
            used[c] += 1;
            if self.finishes(at + 1, used, c + 1, streak) {
                self.out[at] |= 1 << c;
                any = true;
            }
            used[c] -= 1;
        }
        self.memo[key] = 1 + u8::from(any);
        any
    }
}
