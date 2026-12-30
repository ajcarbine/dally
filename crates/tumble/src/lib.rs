//! Dally Tumble core.
//!
//! Swap two neighboring tiles to line up three or more of a color. They go, the ones above fall,
//! and more drop in to fill the gaps, which can line up more. Longer lines leave power-ups. The goal
//! is a number of points. If no swap lines anything up before then, the board is lost, though any swap
//! can be taken back. An endless game has no goal, so that's the only way it ends.

pub mod board;
pub mod deal;
pub mod game;

pub use board::{Board, Power, Setup, Spot, Step, Swap};
pub use deal::{Level, LEVELS};
pub use game::Game;
