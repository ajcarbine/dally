//! Dally Sudoku core.
//!
//! Puzzles are graded by the hardest technique a person needs to finish them,
//! and every one can be finished by logic alone. The same solver writes the
//! hints, so a hint is always a step the player could have found.

pub mod board;
pub mod game;
pub mod generator;
pub mod solver;

pub use game::{Game, Hint};
pub use generator::{Level, Puzzle};
pub use solver::{Step, Technique};
