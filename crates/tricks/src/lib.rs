//! Dally Tricks core: Hearts and Spades, for one person and three computer
//! players.
//!
//! The computer players never see more than a person in their seat would.
//! They're handed a [`View`], which has no one else's cards in it, and even
//! their random numbers come from that view alone.

pub mod cards;
pub mod game;
pub mod player;
pub mod round;
pub mod simple;

pub use cards::{Card, Set};
pub use game::{Act, Game, Phase, Table};
pub use player::{Level, View};
pub use round::{Kind, Round, Trick};
