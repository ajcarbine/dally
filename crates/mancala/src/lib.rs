//! Dally Mancala core: the version also called Kalah, for two people or one and a computer player.

pub mod board;
pub mod game;
pub mod player;

pub use board::{Board, HOLLOWS, PITS, Sown, store};
pub use game::{Game, Settings, YOU};
pub use player::{Level, Why};
