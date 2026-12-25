//! Dally Whittle core.
//!
//! A square grid of numbers, with a total for each row and column. Cross out
//! numbers until what's left makes every total, by adding or by multiplying. A
//! puzzle is only used once the solver has finished it by logic, one line at a
//! time, so each has exactly one solution. The same solver writes the hints.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;

pub use game::Game;
pub use generator::{generate, Puzzle};
pub use grid::{Grid, Op, KEEP, OPEN, OPS, OUT};
pub use solver::{Level, Reason, Solver, Step, LEVELS, REASONS};
