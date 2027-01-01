//! Dally Rubble core: a brick breaker, played with a paddle in real time.
//!
//! The screen says where the paddle is and how much time has passed. Time is
//! taken in small steps of one size, so a slow screen plays the same game as a
//! fast one. Clearing a board leads to another, until the balls run out or a
//! brick gets past the line.

pub mod brick;
pub mod game;
pub mod generate;
pub mod layouts;
pub mod paint;
pub mod sprites;

pub use brick::{Brick, Kind, Power};
pub use game::{
    Drop, Event, Game, CELLS, DROP, HEIGHT, HIDDEN, LIMIT, LINE, MOST_BALLS, PADDLE_H, PADDLE_Y, RADIUS, ROW, ROWS,
    VIEW, WIDE_FOR, WIDTH,
};
pub use layouts::LAYOUTS;
