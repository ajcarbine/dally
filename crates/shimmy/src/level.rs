//! What makes a board easy or hard.
//!
//! The levels go by the fewest moves. Up to about 15, it's enough to keep bringing the large
//! block closer. Between 16 and 30, that stops working, and other blocks have to go the long way
//! around first. Past that, there's a lot more to look through, and the large block has to back
//! away as well, more often the longer it is. The gaps between levels keep them apart.

use crate::board::Layout;
use crate::search::{Boards, Mix};
use dally_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    Easy,
    Medium,
    Hard,
    Expert,
}

pub const LEVELS: [Level; 4] = [Level::Easy, Level::Medium, Level::Hard, Level::Expert];

const fn mix(tall: usize, wide: usize) -> Mix {
    Mix { tall, wide }
}

impl Level {
    pub fn from_u8(n: u8) -> Option<Self> {
        LEVELS.get(n as usize).copied()
    }

    /// The least and most moves a board can take, going out included.
    pub const fn moves(self) -> (usize, usize) {
        match self {
            Level::Easy => (9, 15),
            Level::Medium => (21, 29),
            Level::Hard => (39, 56),
            Level::Expert => (76, 139),
        }
    }

    /// The mixes of blocks it uses. Each has hundreds of boards in range, or thousands.
    pub const fn mixes(self) -> &'static [Mix] {
        match self {
            Level::Easy => const { &[mix(2, 1), mix(4, 0), mix(3, 1), mix(2, 2), mix(4, 1), mix(3, 2), mix(2, 3)] },
            Level::Medium => const { &[mix(4, 0), mix(3, 1), mix(2, 2), mix(0, 4), mix(4, 1), mix(3, 2), mix(1, 4)] },
            Level::Hard => const { &[mix(3, 1), mix(2, 2), mix(1, 3), mix(4, 1), mix(3, 2), mix(2, 3), mix(1, 4)] },
            Level::Expert => const { &[mix(4, 1), mix(3, 2), mix(2, 3), mix(1, 4)] },
        }
    }

    /// A board, and the fewest moves it takes.
    pub fn board(self, rng: &mut Rng) -> (Layout, usize) {
        let mixes = self.mixes();
        // Without the last move, which is always going out.
        let (low, high) = (self.moves().0 - 1, self.moves().1 - 1);
        let boards = Boards::new(mixes[rng.below(mixes.len())], high);
        // Most of them are at one end, so choose the number of moves first.
        let moves = low + rng.below(high.min(boards.most()) - low + 1);
        let taking = boards.taking(moves, moves);
        (taking[rng.below(taking.len())], moves + 1)
    }
}
