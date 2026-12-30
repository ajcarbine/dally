//! Dally Tumble core.
//!
//! Swap two neighboring tiles to line up three or more of a color. They go, the ones above fall,
//! and more drop in to fill the gaps, which can line up more. Longer lines leave power-ups. The goal
//! is a number of points, and only so many tiles are waiting to drop in. If no swap lines anything up
//! before then, the board is lost, though any swap can be taken back.
//!
//! An endless game has no goal, and tiles never stop dropping in. It's over when no swap is left.

pub mod board;
pub mod deal;
pub mod game;
pub mod solver;

pub use board::{Board, Endless, Power, Setup, Spot, Step, Swap};
pub use deal::{Level, LEVELS};
pub use game::Game;
pub use solver::{play, solve};
