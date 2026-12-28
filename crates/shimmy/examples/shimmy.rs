//! Shows a board for each size and level, and how they come out on average. Pass the first seed.
//!
//!     cargo run --release -p dally-shimmy --example shimmy -- 1

use dally_shimmy::{Game, Kind, Level, Size, LEVELS, SIZES};
use std::time::{Duration, Instant};

const BOARDS: u64 = 40;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    // One at a time, so the times are fair.
    for size in SIZES {
        LEVELS.iter().for_each(|&level| println!("{}", page(size, level, first)));
    }
}

fn page(size: Size, level: Level, first: u64) -> String {
    let (mut total, mut slowest, mut hint, mut moves) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);
    let mut out = String::new();
    for seed in first..first + BOARDS {
        let start = Instant::now();
        let game = Game::new(size, level, seed);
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
    format!("{out}\n{size:?} {level:?}: {} moves on average\n  took {:.1?} on average, {slowest:.1?} at most, and {hint:.1?} at most for a hint\n", moves / n as usize, total / n)
}

/// A letter for each block, with the large one as #.
fn draw(game: &Game) -> String {
    let tray = game.tray();
    let mut squares = vec!['.'; tray.squares()];
    for (i, (&kind, &at)) in game.kinds().iter().zip(game.places()).enumerate() {
        let name = if kind == Kind::Main { '#' } else { (b'a' + i as u8) as char };
        tray.covers(kind, at as usize).expect("on the tray").for_each(|c| squares[c] = name);
    }
    let mut rows: Vec<String> = squares.chunks(tray.size.0).map(|row| row.iter().map(char::to_string).collect::<Vec<_>>().join(" ")).collect();
    // The opening, below its columns.
    rows.push((0..tray.size.0).map(|x| if (tray.opening..tray.opening + tray.main.0).contains(&x) { "v " } else { "  " }).collect());
    rows.join("\n")
}
