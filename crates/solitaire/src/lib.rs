//! Dally Solitaire core: Klondike (draw one or three), FreeCell, Yukon, Golf,
//! TriPeaks, and Pyramid.
//!
//! Every deal is one a solver has already won, so no game is lost before it
//! starts. The same solvers find the hints.

pub mod columns;
pub mod game;
pub mod solver;
pub mod spread;
pub mod table;

pub use game::Game;
pub use table::{Card, Kind, Move, Table};
