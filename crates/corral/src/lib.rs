//! Dally Corral core: balls bounce around a field, and walls close off the
//! parts they aren't in, in real time.
//!
//! The screen says where to build and how much time has passed. Time is taken in
//! small steps of one size, so a slow screen plays the same game as a fast one.

pub mod game;

pub use game::{Aim, CELLS, Cell, Event, FEWEST_BALLS, Game, HEIGHT, LEVELS, Level, MOST_BALLS, RADIUS, WIDTH};
