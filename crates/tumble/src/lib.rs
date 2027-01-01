//! Dally Tumble core.
//!
//! Swap two neighboring tiles to line up three or more of a color. They go, the ones above fall,
//! and more drop in to fill the gaps, which can line up more. Longer lines leave power-ups. Some
//! squares start covered, and clearing a tile on one uncovers it. The goal is to uncover them all. If no swap
//! lines anything up before then, the board is lost, though any swap can be taken back. An endless game has
//! nothing to uncover, so that's the only way it ends.

pub mod board;
pub mod deal;
pub mod game;

pub use board::{Board, Power, Setup, Spot, Step, Swap};
pub use deal::{Level, LEVELS};
pub use game::Game;
