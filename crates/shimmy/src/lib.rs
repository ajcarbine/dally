//! Dally Shimmy core.
//!
//! Blocks of four shapes fill a small tray, apart from two empty squares. Slide them around to
//! bring the large one to the opening, and out through it. A move is one block sliding any
//! distance, around corners too, before another one moves. The large one only goes out in a
//! straight line, so coming in from the side and then going out is two.
//!
//! The tray is small enough to look through every position. Working back from those with the
//! large block about to go out gives the fewest moves for every board, so each has a way out, and
//! its length is known.

pub mod board;
pub mod game;
pub mod level;
pub mod search;

pub use board::{Kind, Layout, Slides, GOAL, H, OUT, SQUARES, W};
pub use game::Game;
pub use level::{Level, LEVELS};
pub use search::{way_out, Boards, Mix};
