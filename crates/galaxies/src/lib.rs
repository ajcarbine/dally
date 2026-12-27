//! Dally Galaxies core.
//!
//! The puzzle is Galaxies, from Simon Tatham's Portable Puzzle Collection. The
//! generator and solver here are Dally's own. A puzzle is only used once the
//! solver has finished it by logic, so each has exactly one solution. The same
//! solver writes the hints.
//!
//! A galaxy is named by its dot. Every square but those the dot touches has an
//! "opposite" for each dot: where it lands when turned halfway around. A galaxy
//! that has one of them has both.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;

pub use game::{Board, Game, Marked};
pub use generator::{generate, Puzzle};
pub use grid::{Grid, Set, NONE};
pub use solver::{Level, Reason, Solver, Step, LEVELS};
