//! Dally Rubble core: a brick breaker, played with a paddle in real time.
//!
//! The screen says where the paddle is and how much time has passed. Time is
//! taken in small steps of one size, so a slow screen plays the same game as a
//! fast one. There's no score.

pub mod game;
pub mod layouts;

pub use game::{Game, Hit, CELLS, HEIGHT, LIMIT, LINE, PADDLE_H, PADDLE_Y, RADIUS, ROW, ROWS, WIDTH};
pub use layouts::LAYOUTS;
