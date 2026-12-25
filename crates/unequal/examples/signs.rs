//! Shows a puzzle of each kind, and how they come out on average. Pass the first seed.
//!
//!     cargo run --release -p dally-unequal --example signs -- 1

use dally_unequal::{Game, Mode, Puzzle, Solver, LEVELS, MODES, SIZES, TECHNIQUES};
use std::time::{Duration, Instant};

const PUZZLES: u64 = 100;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    for (mode, size) in MODES.into_iter().flat_map(|m| SIZES.map(move |s| (m, s))) {
        for level in LEVELS {
            let (mut givens, mut signs, mut used) = (0, 0, [0; TECHNIQUES.len()]);
            let (mut total, mut slowest) = (Duration::ZERO, Duration::ZERO);
            for seed in first..first + PUZZLES {
                let start = Instant::now();
                let game = Game::new(size, mode, level, seed).expect("in range");
                let took = start.elapsed();
                total += took;
                slowest = slowest.max(took);
                let puzzle = game.puzzle();
                givens += puzzle.givens.iter().filter(|&&v| v != 0).count();
                signs += puzzle.rules.signs.len() + puzzle.rules.gaps.iter().filter(|g| g.bar).count();
                if seed == first {
                    println!("{}", draw(puzzle));
                }
                let mut solver = Solver::new(&puzzle.rules, &puzzle.givens);
                while let Some(step) = solver.next_step(level.hardest(mode)) {
                    used[step.technique as usize] += 1;
                    solver.apply(&step);
                }
            }
            let each = |n: usize| n as f64 / PUZZLES as f64;
            let (name, clue) = if mode == Mode::Unequal { ("", "signs") } else { ("Adjacent ", "bars") };
            println!("{name}{size}x{size}, {level:?}: {:.1} numbers and {:.1} {clue}", each(givens), each(signs));
            println!("  took {:.1?} on average, {slowest:.1?} at most", total / PUZZLES as u32);
            let steps = TECHNIQUES.iter().zip(used).filter(|&(_, n)| n > 0).map(|(t, n)| format!("{t:?} {:.1}", each(n)));
            println!("  steps: {}\n", steps.collect::<Vec<_>>().join(", "));
        }
    }
}

fn draw(puzzle: &Puzzle) -> String {
    let n = puzzle.rules.size;
    let sign = |a: usize, b: usize, [up, down]: [char; 2]| {
        let is = |low, high| puzzle.rules.signs.iter().any(|s| s.low == low && s.high == high);
        let bar = puzzle.rules.gaps.iter().any(|g| g.bar && g.cells == [a, b]);
        if bar { if b == a + 1 { '|' } else { '-' } } else if is(a, b) { up } else if is(b, a) { down } else { ' ' }
    };
    let mut out = String::new();
    for c in 0..n * n {
        out.push(if puzzle.givens[c] == 0 { '.' } else { (b'0' + puzzle.givens[c]) as char });
        if c % n < n - 1 {
            out.extend([' ', sign(c, c + 1, ['<', '>']), ' ']);
        } else if c < n * n - 1 {
            let below = (c + 1 - n..=c).map(|a| format!("{}   ", sign(a, a + n, ['^', 'v'])));
            out.push_str(&format!("\n{}\n", below.collect::<String>()));
        }
    }
    out
}
