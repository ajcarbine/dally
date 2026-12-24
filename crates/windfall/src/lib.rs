//! Dally Windfall core: a bubble shooter, played in turns.
//!
//! Nothing moves until the player shoots, only colors in view are dealt, and
//! undo is unlimited. So every board can be cleared. The aim line and the shot
//! use the same tracing, so a bubble lands where the line says it will.

pub mod board;
pub mod game;

pub use board::{Board, Cleared, Power, Trace, HIDDEN, LIMIT, ROWS, SHOOTER, WIDTH};
pub use game::{Game, Hint, Outcome};
