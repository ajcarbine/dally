//! Dally Bridges core.
//!
//! The puzzle is Bridges, from Simon Tatham's Portable Puzzle Collection. The
//! generator and solver here are Dally's own. A puzzle is only used once the
//! solver has finished it by logic, so each has exactly one solution. The same
//! solver writes the hints.
//!
//! Two islands that could be joined have a "way" between them, whether or not
//! there's a bridge on it. A board is what's on each way.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;

pub use game::{Clashes, Game};
pub use generator::{generate, Puzzle};
pub use grid::{Grid, Island, Set, Way, NONE};
pub use solver::{Level, Reason, Solver, Step, LEVELS};
