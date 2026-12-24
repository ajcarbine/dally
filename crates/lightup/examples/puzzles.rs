//! Shows a few boards of each kind, and how they come out on average. Pass the first seed.
//!
//!     cargo run --release -p dally-lightup --example puzzles -- 1

use dally_lightup::solver::REASONS;
use dally_lightup::{Game, Square, LEVELS};
use std::time::{Duration, Instant};

const BOARDS: u64 = 100;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    for (w, h) in [(7, 7), (10, 10), (10, 14)] {
        for level in LEVELS {
            let (mut walls, mut numbers, mut bulbs, mut reasons) = (0, 0, 0, [0; REASONS.len()]);
            let (mut total, mut slowest) = (Duration::ZERO, Duration::ZERO);
            for seed in first..first + BOARDS {
                let start = Instant::now();
                let mut game = Game::new(w, h, level, seed).expect("in range");
                let took = start.elapsed();
                total += took;
                slowest = slowest.max(took);
                walls += w * h - game.grid().open.len();
                numbers += game.grid().numbers().count();
                bulbs += game.puzzle().solution.len();
                if seed == first {
                    println!("{}", draw(&game));
                }
                while let Some(step) = game.hint() {
                    reasons[step.reason as usize] += 1;
                    game.fill(&step.squares, step.what);
                }
            }
            let each = |n: usize| n as f64 / BOARDS as f64;
            println!("{w}x{h} {level:?}: {:.1} walls, {:.1} numbers, {:.1} bulbs", each(walls), each(numbers), each(bulbs));
            println!("  took {:.1?} on average, {slowest:.1?} at most", total / BOARDS as u32);
            let steps = REASONS.iter().zip(reasons).map(|(r, n)| format!("{r:?} {:.1}", each(n)));
            println!("  steps: {}\n", steps.collect::<Vec<_>>().join(", "));
        }
    }
}

fn draw(game: &Game) -> String {
    let grid = game.grid();
    let square = |c: usize| match grid.squares[c] {
        Square::Wall(Some(n)) => n.to_string(),
        Square::Wall(None) => "#".into(),
        Square::Open if game.puzzle().solution.contains(c) => "o".into(),
        Square::Open => ".".into(),
    };
    let row = |y: usize| (0..grid.w).map(|x| square(y * grid.w + x)).collect::<Vec<_>>().join(" ");
    (0..grid.h).map(row).collect::<Vec<_>>().join("\n")
}
