//! The numbers, their totals, and which squares share a line.

/// Undecided.
pub const OPEN: u8 = 0;
/// Crossed out.
pub const OUT: u8 = 1;
/// Marked as staying.
pub const KEEP: u8 = 2;

/// Smaller grids and numbers might never need the harder levels.
pub const SIZES: std::ops::RangeInclusive<usize> = 5..=8;
/// The highest number a grid can go up to.
pub const TOPS: std::ops::RangeInclusive<usize> = 9..=19;

/// Lines are numbered rows first, then columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub size: usize,
    /// In reading order.
    pub numbers: Vec<u8>,
    /// One for each line.
    pub totals: Vec<u32>,
}

impl Grid {
    /// The grid whose totals come from crossing out the squares marked `OUT`.
    pub fn new(size: usize, numbers: Vec<u8>, marks: &[u8]) -> Self {
        let mut grid = Grid { size, numbers, totals: Vec::new() };
        grid.totals = (0..size * 2).map(|l| grid.remaining(marks, l)).collect();
        grid
    }

    /// The squares in a line.
    pub fn line(&self, line: usize) -> impl Iterator<Item = usize> + Clone + use<> {
        let n = self.size;
        (0..n).map(move |i| if line < n { line * n + i } else { i * n + line - n })
    }

    fn sum(&self, line: usize, of: impl Fn(usize) -> bool) -> u32 {
        self.line(line).filter(|&c| of(c)).map(|c| self.numbers[c] as u32).sum()
    }
    /// What a line adds up to, without the numbers crossed out.
    pub fn remaining(&self, marks: &[u8], line: usize) -> u32 {
        self.sum(line, |c| marks[c] != OUT)
    }
    /// What the numbers marked as staying add up to.
    pub fn kept(&self, marks: &[u8], line: usize) -> u32 {
        self.sum(line, |c| marks[c] == KEEP)
    }
}
