//! Dally Pinball core: a ball, two flippers, and whatever a table puts in the way.
//!
//! The screen says which flippers are held and how much time has passed. Time is
//! taken in small steps of one size, so a slow screen plays the same game as a
//! fast one. Tables are text, in `tables/`.

pub mod game;
pub mod table;

pub use game::{Event, Game, InPlay, Task, What};
pub use table::{Drop, Flipper, Goal, Hole, Job, Machine, Pinwheel, Ramp, Roll, Round, Shape, Side, Sling, Table, Veg, ARCADE, DOOR, FAIR, FORGE, HEIGHT, KITCHEN, MINE, PIECES, PLAIN, RADIUS, REEF, THICK, WIDTH};
