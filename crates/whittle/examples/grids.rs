//! Shows a puzzle of each kind, and how they come out on average. Pass the first seed.
//!
//!     cargo run --release -p dally-whittle --example grids -- 1

use dally_whittle::{Game, Op, KEEP, LEVELS, REASONS};
use std::time::{Duration, Instant};

const PUZZLES: u64 = 100;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    for (op, top) in [(Op::Add, 9), (Op::Add, 19), (Op::Multiply, 9), (Op::Multiply, 12)] {
        for size in 5..=8 {
            for level in LEVELS {
                let (mut kept, mut reasons) = (0, [0; REASONS.len()]);
                let (mut total, mut slowest) = (Duration::ZERO, Duration::ZERO);
                for seed in first..first + PUZZLES {
                    let start = Instant::now();
                    let mut game = Game::new(op, size, top, level, seed).expect("in range");
                    let took = start.elapsed();
                    total += took;
                    slowest = slowest.max(took);
                    kept += game.puzzle().solution.iter().filter(|&&s| s == KEEP).count();
                    if seed == first {
                        println!("{}", draw(&game));
                    }
                    while let Some(step) = game.hint() {
                        reasons[step.reason as usize] += 1;
                        game.mark(&step.cells, step.mark);
                    }
                }
                let each = |n: usize| n as f64 / PUZZLES as f64;
                println!("{op:?} {size}x{size}, {} to {top}, {level:?}: {:.1} stay", op.lowest(), each(kept));
                println!("  took {:.1?} on average, {slowest:.1?} at most", total / PUZZLES as u32);
                let steps = REASONS.iter().zip(reasons).map(|(r, n)| format!("{r:?} {:.1}", each(n)));
                println!("  steps: {}\n", steps.collect::<Vec<_>>().join(", "));
            }
        }
    }
}

/// Totals above and to the left, and brackets around the numbers that stay.
fn draw(game: &Game) -> String {
    let grid = game.grid();
    let n = grid.size;
    let above: String = grid.totals[n..].iter().map(|t| format!("{t:>4} ")).collect();
    let square = |c: usize| match game.puzzle().solution[c] {
        KEEP => format!("{:>5}", format!("[{}]", grid.numbers[c])),
        _ => format!("{:>4} ", grid.numbers[c]),
    };
    let row = |y: usize| format!("{:>4} |{}", grid.totals[y], (0..n).map(|x| square(y * n + x)).collect::<String>());
    std::iter::once(format!("      {above}")).chain((0..n).map(row)).collect::<Vec<_>>().join("\n")
}
