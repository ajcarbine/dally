//! Dally Mahjong core: clear a stack of tiles by matching free pairs.
//!
//! Every board is dealt by taking an imaginary stack apart, so it can always
//! be cleared. A solver finds the hints, and the way back from a dead end.

pub mod deal;
pub mod game;
pub mod shape;
pub mod solver;
pub mod stack;

pub use deal::Level;
pub use game::Game;
pub use shape::{shapes, Shape, Spot};
pub use stack::{Pair, Stack, Tiles};
