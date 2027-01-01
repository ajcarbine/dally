//! The shape of a board, and what makes it right.
//!
//! Every line (a row or a column) has the same number of each color. With two
//! colors, no three squares in a line match, as in the original. With three, no
//! three that touch can match, even around a corner. Going by lines alone does
//! little there, since a pair only rules out one color of three. Allowing no
//! pairs at all leaves every 2×2 block with a matching diagonal, and allowing
//! them only in rows makes boards look like bricks.

/// Squares hold 0 for empty, or a color from 1.
pub const EMPTY: u8 = 0;

/// The most squares of one color allowed together.
const TOGETHER: usize = 2;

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
    /// `None` if the colors can't be shared out evenly, or the size is out of
    /// range. Three colors need more room: at 6×6, only easy puzzles turn up.
    pub fn new(w: usize, h: usize, colors: usize, unique: bool) -> Option<Self> {
        let least = if colors == 3 { 9 } else { 6 };
        let fits = |side: usize| (least..=14).contains(&side) && side.is_multiple_of(colors);
        ((2..=3).contains(&colors) && fits(w) && fits(h)).then_some(Rules { w, h, colors, unique })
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

    /// The squares that would be too many together with `cell` in this color.
    /// Empty if it's fine there.
    pub fn crowd(&self, board: &[u8], cell: usize, color: u8) -> Vec<usize> {
        let (w, h) = (self.w, self.h);
        let mut out = Vec::new();
        if self.colors == 2 {
            let (x, y) = (cell % w, cell / w);
            let walk = |step: isize, most: usize| {
                let ahead = (1..=most as isize).map(move |k| cell.wrapping_add_signed(step * k));
                ahead.take_while(|&c| board[c] == color)
            };
            let down = w as isize;
            for (back, on) in [(walk(-1, x), walk(1, w - 1 - x)), (walk(-down, y), walk(down, h - 1 - y))] {
                if back.clone().count() + on.clone().count() >= TOGETHER {
                    out.extend(back.chain(on));
                }
            }
            return out;
        }
        // Everything of this color that it would touch, directly or through others.
        let mut next = Some(cell);
        let mut done = 0;
        while let Some(c) = next {
            let (x, y) = (c % w, c / w);
            let beside = [(x > 0, 1, 0), (y > 0, w, 0), (x + 1 < w, 0, 1), (y + 1 < h, 0, w)];
            for n in beside.into_iter().filter(|b| b.0).map(|(_, less, more)| c + more - less) {
                if n != cell && board[n] == color && !out.contains(&n) {
                    out.push(n);
                }
            }
            next = out.get(done).copied();
            done += 1;
        }
        if out.len() < TOGETHER {
            out.clear();
        }
        out
    }

    /// Squares of one color that are too many together.
    pub fn crowded(&self, board: &[u8]) -> Vec<usize> {
        (0..board.len()).filter(|&c| board[c] != EMPTY && !self.crowd(board, c, board[c]).is_empty()).collect()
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
        self.crowded(board).is_empty() && self.extras(board).is_empty() && self.twins(board).is_empty()
    }
}

/// Which colors each square of a line can still be, given what every square
/// could be to begin with. All empty if the line can't be finished.
pub fn narrow(sets: &[u8], colors: usize, quota: usize) -> Vec<u8> {
    let memo = vec![0; sets.len() * (quota + 1) * (quota + 1) * 4 * (TOGETHER + 1)];
    let mut search = Search { sets, colors, quota, memo, out: vec![0; sets.len()] };
    search.finishes(0, &mut [0; 3], 0, 0);
    search.out
}

struct Search<'a> {
    sets: &'a [u8],
    colors: usize,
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
        let counts = (at * (self.quota + 1) + used[0]) * (self.quota + 1) + used[1];
        let key = (counts * 4 + last) * (TOGETHER + 1) + streak;
        if self.memo[key] != 0 {
            return self.memo[key] == 2;
        }
        let mut any = false;
        for c in 0..self.colors {
            let streak = if last == c + 1 { streak + 1 } else { 1 };
            if self.sets[at] & (1 << c) == 0 || used[c] == self.quota || streak > TOGETHER {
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
