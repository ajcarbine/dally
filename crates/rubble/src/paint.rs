//! The colors of bricks. The screen decides what each looks like in each theme.

/// None is close to a power-up's color, or to the red of a brick that bursts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Berry = 1,
    Rust = 2,
    Gold = 3,
    Moss = 4,
    Pine = 5,
    Teal = 6,
    Azure = 7,
    Indigo = 8,
    Plum = 9,
    Slate = 10,
}

impl Paint {
    /// They're numbered from 1. 0 is no brick.
    pub const COUNT: u8 = 10;
}

use Paint::*;

/// Colors that go together. The first ones cover the most.
pub const PALETTES: &[[Paint; 4]] = &[
    [Berry, Gold, Plum, Rust],
    [Teal, Azure, Gold, Indigo],
    [Moss, Berry, Gold, Pine],
    [Indigo, Berry, Plum, Azure],
    [Pine, Gold, Moss, Teal],
    [Rust, Teal, Gold, Slate],
    [Berry, Azure, Gold, Teal],
    [Azure, Rust, Slate, Gold],
    [Plum, Moss, Slate, Gold],
    [Slate, Azure, Indigo, Teal],
    [Plum, Teal, Gold, Indigo],
    [Indigo, Teal, Moss, Gold],
    [Rust, Gold, Berry, Pine],
    [Azure, Gold, Indigo, Slate],
];
