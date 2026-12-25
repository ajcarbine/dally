//! The grid, its signs, and what they allow. Squares are numbered in reading
//! order. Lines are numbered rows first, then columns.

/// Bigger grids wouldn't leave room on a phone for notes and signs both.
pub const SIZES: std::ops::RangeInclusive<usize> = 4..=7;

pub const fn bit(number: u8) -> u16 {
    1 << (number - 1)
}
/// The numbers in a set, in ascending order.
pub fn numbers(set: u16) -> impl Iterator<Item = u8> {
    (1..=16).filter(move |&d| set & bit(d) != 0)
}
/// Every number above this one, whether or not the grid goes that high.
pub const fn above(number: u8) -> u16 {
    !0 << number
}
/// Every number below this one.
pub const fn below(number: u8) -> u16 {
    bit(number) - 1
}

/// The numbers one away from this one, whether or not the grid goes that high.
pub const fn beside(number: u8) -> u16 {
    bit(number) << 1 | bit(number) >> 1
}

/// What the clues between squares say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    /// Some have a sign, for which is higher.
    Unequal = 0,
    /// A bar is between two squares that touch if their numbers are one apart,
    /// and only then, so a gap with no bar is a clue too.
    Adjacent = 1,
}

pub const MODES: [Mode; 2] = [Mode::Unequal, Mode::Adjacent];

impl Mode {
    pub fn from_u8(mode: u8) -> Option<Self> {
        MODES.get(mode as usize).copied()
    }
}

/// A sign between two squares that touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sign {
    /// The square with the lower number.
    pub low: usize,
    pub high: usize,
}

/// Where two squares touch, in Adjacent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    /// In reading order.
    pub cells: [usize; 2],
    /// Whether their numbers are one apart.
    pub bar: bool,
}

impl Gap {
    /// What a number on one side rules out on the other.
    pub fn ruled_out(&self, number: u8) -> u16 {
        if self.bar { !beside(number) } else { beside(number) | bit(number) }
    }
    /// The square across from this one, if it's one of the two.
    pub fn across(&self, cell: usize) -> Option<usize> {
        let [a, b] = self.cells;
        if cell == a { Some(b) } else { (cell == b).then_some(a) }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub size: usize,
    /// None in Adjacent.
    pub signs: Vec<Sign>,
    /// Every gap in Adjacent, with a bar or not. None in Unequal.
    pub gaps: Vec<Gap>,
}

impl Rules {
    /// Every clue there could be between the squares of a finished grid.
    pub fn new(size: usize, mode: Mode, solution: &[u8]) -> Self {
        let mut rules = Rules { size, ..Rules::default() };
        for a in 0..size * size {
            for b in [a + 1, a + size] {
                if b >= size * size || !rules.touch(a, b) {
                    continue;
                }
                match mode {
                    Mode::Unequal if solution[a] < solution[b] => rules.signs.push(Sign { low: a, high: b }),
                    Mode::Unequal => rules.signs.push(Sign { low: b, high: a }),
                    Mode::Adjacent => {
                        rules.gaps.push(Gap { cells: [a, b], bar: solution[a].abs_diff(solution[b]) == 1 })
                    }
                }
            }
        }
        rules
    }
    pub fn mode(&self) -> Mode {
        if self.gaps.is_empty() { Mode::Unequal } else { Mode::Adjacent }
    }
    pub fn squares(&self) -> usize {
        self.size * self.size
    }
    /// The set of every number the grid uses.
    pub fn all(&self) -> u16 {
        below(self.size as u8 + 1)
    }
    pub fn line(&self, line: usize) -> Vec<usize> {
        let n = self.size;
        (0..n).map(|i| if line < n { line * n + i } else { i * n + line - n }).collect()
    }
    /// The row and column a square is in.
    pub fn through(&self, cell: usize) -> [usize; 2] {
        [cell / self.size, self.size + cell % self.size]
    }
    /// Whether two different squares share a row or column.
    pub fn sees(&self, a: usize, b: usize) -> bool {
        let n = self.size;
        a != b && (a / n == b / n || a % n == b % n)
    }
    /// Whether two squares are side by side.
    pub fn touch(&self, a: usize, b: usize) -> bool {
        self.sees(a, b) && [1, self.size].contains(&a.abs_diff(b))
    }

    /// What a number in `cell` rules out in every other square, by square.
    pub fn ruled_out(&self, cell: usize, number: u8) -> Vec<(usize, u16)> {
        let line = (0..self.squares()).filter(|&c| self.sees(cell, c)).map(|c| (c, bit(number)));
        let signs = self.signs.iter().filter_map(|s| match cell {
            c if c == s.low => Some((s.high, below(number))),
            c if c == s.high => Some((s.low, above(number))),
            _ => None,
        });
        let gaps = self.gaps.iter().filter_map(|g| Some((g.across(cell)?, g.ruled_out(number))));
        line.chain(signs).chain(gaps).collect()
    }

    /// The numbers that wouldn't break a rule in each empty square, going only by
    /// the numbers already in. Filled squares are empty sets.
    pub fn candidates(&self, values: &[u8]) -> Vec<u16> {
        let mut marks = vec![self.all(); self.squares()];
        for (cell, &value) in values.iter().enumerate().filter(|&(_, &v)| v != 0) {
            for (c, set) in self.ruled_out(cell, value) {
                marks[c] &= !set;
            }
        }
        for (mark, _) in marks.iter_mut().zip(values).filter(|&(_, &v)| v != 0) {
            *mark = 0;
        }
        marks
    }

    /// Signs that can't be true any more, or gaps in Adjacent, by their place in
    /// the list. For a sign, the lowest number on its high side or the highest on
    /// its low side is enough, whatever goes on the other.
    pub fn broken(&self, values: &[u8]) -> Vec<usize> {
        let signs = self.signs.iter().map(|s| {
            let (low, high) = (values[s.low], values[s.high]);
            low as usize == self.size || high == 1 || (low != 0 && high != 0 && low >= high)
        });
        let gaps = self.gaps.iter().map(|g| {
            let [a, b] = g.cells.map(|c| values[c]);
            a != 0 && b != 0 && g.bar != (a.abs_diff(b) == 1)
        });
        signs.chain(gaps).enumerate().filter(|&(_, broken)| broken).map(|(i, _)| i).collect()
    }
}
