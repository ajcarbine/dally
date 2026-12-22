//! Dally Signpost core.
//!
//! The generator and solver are a Rust port of the ones in Simon Tatham's
//! Portable Puzzle Collection (`signpost.c`). A puzzle is only used once the
//! solver has finished it by logic, so each has exactly one solution. The same
//! solver writes the hints.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;

pub use game::{Change, Conflict, Game, Label, Preview, Refusal};
pub use generator::{generate, Puzzle};
pub use grid::{Grid, NONE};
pub use solver::{Position, Reason, Step};
