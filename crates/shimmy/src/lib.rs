//! Dally Shimmy core.
//!
//! Blocks fill a small tray, apart from a few empty squares. Slide them around to bring the main
//! one to the opening, and out through it. A move is one block sliding any distance, around corners
//! too, before another one moves. The main one only goes out in a straight line, so coming in from
//! the side and then going out is two.
//!
//! The tray, the main block, the opening, and the empty squares are different from one puzzle to
//! the next. All of them are small enough to look through every position in reach. Working back from
//! those with the main block about to go out gives the fewest moves for each, so every board has
//! a way out, and its length is known.

pub mod board;
pub mod game;
pub mod level;
pub mod search;

pub use board::{Kind, Layout, Slides, Tray, KINDS};
pub use game::Game;
pub use level::{Choice, Level, Mix, Size, LEVELS, LIMIT, SIZES};
pub use search::{way_out, Reach};
