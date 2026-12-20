//! Dally Minesweeper core.
//!
//! The generator and solver are a Rust port of the ones in Simon Tatham's
//! Portable Puzzle Collection (`mines.c`), which guarantee every board can
//! be solved from the first click without guessing.

pub mod game;
pub mod generator;
pub mod grid;
pub mod solver;

pub use dally_rng as rng;
pub use game::{cell, Game, Status};
pub use grid::Grid;
