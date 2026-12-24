//! Dally Loopy core.
//!
//! The puzzle is Loopy, from Simon Tatham's Portable Puzzle Collection, with the same board
//! types. The tilings, generator, and solver here are Dally's own. A puzzle is only used once
//! the solver has finished it by logic, so each has exactly one solution. The same solver
//! writes the hints.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;
pub mod tiling;

pub use game::{Clashes, Game};
pub use generator::{generate, Puzzle};
pub use grid::{Grid, Shape};
pub use solver::{Clue, Level, Reason, Solver, Step, LEVELS, LINE, NONE, OPEN};
pub use tiling::{Kind, KINDS};
