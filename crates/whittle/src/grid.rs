//! The numbers, their totals, and which squares share a line.

/// Undecided.
pub const OPEN: u8 = 0;
/// Crossed out.
pub const OUT: u8 = 1;
/// Marked as staying.
pub const KEEP: u8 = 2;

/// How a line's numbers make its total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    Add = 0,
    Multiply = 1,
}

pub const OPS: [Op; 2] = [Op::Add, Op::Multiply];

impl Op {
    pub fn from_u8(op: u8) -> Option<Self> {
        OPS.get(op as usize).copied()
    }

    /// The lowest number a grid can have. Multiplying by 1 changes nothing, so
    /// whether a 1 stays could never be worked out.
    pub fn lowest(self) -> usize {
        match self {
            Op::Add => 1,
            Op::Multiply => 2,
        }
    }

    /// The highest number a grid can go up to. Lower than 9 might never need the
    /// harder levels. Eight of the highest have to multiply to less than 2³².
    pub fn tops(self) -> std::ops::RangeInclusive<usize> {
        match self {
            Op::Add => 9..=19,
            Op::Multiply => 9..=12,
        }
    }

    pub fn combine(self, numbers: impl Iterator<Item = u32>) -> u32 {
        match self {
            Op::Add => numbers.sum(),
            Op::Multiply => numbers.product(),
        }
    }

    /// What has to go with `part` to make `whole`. `None` if nothing can.
    pub fn rest(self, whole: u32, part: u32) -> Option<u32> {
        match self {
            Op::Add => whole.checked_sub(part),
            Op::Multiply => (whole % part == 0).then(|| whole / part),
        }
    }
}

/// Smaller grids might never need the harder levels.
pub const SIZES: std::ops::RangeInclusive<usize> = 5..=8;

/// Lines are numbered rows first, then columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub op: Op,
    pub size: usize,
    /// In reading order.
    pub numbers: Vec<u8>,
    /// One for each line.
    pub totals: Vec<u32>,
}

impl Grid {
    /// The grid whose totals come from crossing out the squares marked `OUT`.
    pub fn new(op: Op, size: usize, numbers: Vec<u8>, marks: &[u8]) -> Self {
        let mut grid = Grid { op, size, numbers, totals: Vec::new() };
        grid.totals = (0..size * 2).map(|l| grid.remaining(marks, l)).collect();
        grid
    }

    /// The squares in a line.
    pub fn line(&self, line: usize) -> impl Iterator<Item = usize> + Clone + use<> {
        let n = self.size;
        (0..n).map(move |i| if line < n { line * n + i } else { i * n + line - n })
    }

    fn combine(&self, line: usize, of: impl Fn(usize) -> bool) -> u32 {
        self.op.combine(self.line(line).filter(|&c| of(c)).map(|c| self.numbers[c] as u32))
    }
    /// What a line makes, without the numbers crossed out.
    pub fn remaining(&self, marks: &[u8], line: usize) -> u32 {
        self.combine(line, |c| marks[c] != OUT)
    }
    /// What the numbers marked as staying make.
    pub fn kept(&self, marks: &[u8], line: usize) -> u32 {
        self.combine(line, |c| marks[c] == KEEP)
    }
    /// What the undecided numbers that stay have to make, and what those that go
    /// have to. `None` if the line can't make its total any more.
    pub fn split(&self, marks: &[u8], line: usize) -> Option<(u32, u32)> {
        let total = self.totals[line];
        Some((self.op.rest(total, self.kept(marks, line))?, self.op.rest(self.remaining(marks, line), total)?))
    }
}
