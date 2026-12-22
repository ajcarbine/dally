//! Dally Windfall core: a bubble shooter, played in turns.
//!
//! Nothing moves until the player shoots, the ceiling stays where it is, and
//! only colors still on the board are dealt. So there's no way to lose, and
//! every board can be cleared. The aim line and the shot use the same tracing,
//! so a bubble lands where the line says it will.

pub mod board;
pub mod game;

pub use board::{Board, Trace, LIMIT, ROWS, SHOOTER, WIDTH};
pub use game::{Game, Hint, Outcome};
