//! Dally Pinball core: a ball, two flippers, and whatever a table puts in the way.
//!
//! The screen says which flippers are held and how much time has passed. Time is
//! taken in small steps of one size, so a slow screen plays the same game as a
//! fast one. Tables are text, in `tables/`.

pub mod game;
pub mod table;

pub use game::{Event, Game};
pub use table::{Bumper, Flipper, Shape, Side, Sling, Table, HEIGHT, RADIUS, THICK, WIDTH};
