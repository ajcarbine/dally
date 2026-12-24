//! Dally Unruly core.
//!
//! The puzzle is Unruly, from Simon Tatham's Portable Puzzle Collection. The
//! generator and solver here are Dally's own, so that they can work with three
//! colors as well as two. A puzzle is only used once the solver has finished it
//! by logic, so each has exactly one solution. The same solver writes the hints.

pub mod game;
pub mod generator;
pub mod rules;
pub mod solver;

pub use game::{Game, Hint};
pub use generator::{generate, Puzzle};
pub use rules::{Rules, EMPTY};
pub use solver::{Level, Reason, Solver, Step};
