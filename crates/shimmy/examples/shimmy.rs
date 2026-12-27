//! Shows a board for each level, and how they come out on average. Pass the first seed.
//!
//!     cargo run --release -p dally-shimmy --example shimmy -- 1

use dally_shimmy::{Game, Kind, Level, LEVELS, SQUARES, W};
use std::time::{Duration, Instant};

const BOARDS: u64 = 40;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    // One at a time, so the times are fair.
    LEVELS.iter().for_each(|&level| println!("{}", page(level, first)));
}

fn page(level: Level, first: u64) -> String {
    let (mut total, mut slowest, mut hint, mut moves) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);
    let mut out = String::new();
    for seed in first..first + BOARDS {
        let start = Instant::now();
        let game = Game::new(level, seed);
        let took = start.elapsed();
        total += took;
        slowest = slowest.max(took);
        moves += game.fewest();
        let start = Instant::now();
        game.hint();
        hint = hint.max(start.elapsed());
        if seed == first {
            out = draw(&game);
        }
    }
    let n = BOARDS as u32;
    format!("{out}\n{level:?}: {} moves on average\n  took {:.1?} on average, {slowest:.1?} at most, and {hint:.1?} at most for a hint\n", moves / n as usize, total / n)
}

/// A letter for each block, with the large one as #.
fn draw(game: &Game) -> String {
    let mut squares = ['.'; SQUARES];
    for (i, (&kind, &at)) in game.kinds().iter().zip(game.places()).enumerate() {
        let name = if kind == Kind::Large { '#' } else { (b'a' + i as u8) as char };
        kind.squares(at as usize).expect("on the tray").for_each(|c| squares[c] = name);
    }
    squares.chunks(W).map(|row| row.iter().map(char::to_string).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}
