//! Dally Light Up core.
//!
//! The puzzle is Light Up, from Simon Tatham's Portable Puzzle Collection. The
//! generator and solver here are Dally's own. A puzzle is only used once the
//! solver has finished it by logic, so each has exactly one solution. The same
//! solver writes the hints.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;

pub use game::{Clashes, Game};
pub use generator::{generate, Puzzle};
pub use grid::{Grid, Set, Square};
pub use solver::{Level, Reason, Solver, Step, BULB, EMPTY, LEVELS, MARK};
