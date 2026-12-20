//! Dally Solitaire core: Klondike (draw one or three) and FreeCell.
//!
//! Every deal is one the solver has already won, so no game is lost before it
//! starts. The same solver finds the hints.

pub mod game;
pub mod solver;
pub mod table;

pub use game::Game;
pub use table::{Card, Kind, Move, Table};
