//! Dally Unequal core.
//!
//! The puzzle is Unequal, from Simon Tatham's Portable Puzzle Collection. The
//! generator and solver here are Dally's own, so that hints can explain a whole
//! run of signs at once. A puzzle is only used once the solver has finished it
//! by logic, so each has exactly one solution. The same solver writes the hints.

pub mod game;
pub mod generator;
pub mod rules;
pub mod solver;

pub use game::{Game, Hint};
pub use generator::{generate, Puzzle};
pub use rules::{Gap, Mode, Rules, Sign, MODES, SIZES};
pub use solver::{Level, Solver, Step, Technique, LEVELS, TECHNIQUES};
