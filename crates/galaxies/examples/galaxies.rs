//! Shows a few puzzles of each kind, and how they come out on average. Pass the first seed,
//! and a number from 0 to 8 for only one kind.
//!
//!     cargo run --release -p dally-galaxies --example galaxies -- 1

use dally_galaxies::solver::REASONS;
use dally_galaxies::{Game, Level, LEVELS, NONE};
use std::time::{Duration, Instant};

/// It stops at this many of each kind, or after this long.
const BOARDS: u64 = 100;
const LIMIT: Duration = Duration::from_secs(6);

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let only: Option<usize> = std::env::args().nth(2).and_then(|s| s.parse().ok());
    let kinds = [(7, 7), (8, 11), (10, 14)].into_iter().flat_map(|size| LEVELS.map(|level| (size, level)));
    let kinds: Vec<_> = kinds.enumerate().filter(|(k, _)| only.is_none_or(|o| o == *k)).map(|(_, kind)| kind).collect();
    let pages: Vec<String> = std::thread::scope(|scope| {
        let jobs: Vec<_> = kinds.iter().map(|&(size, level)| scope.spawn(move || page(size, level, first))).collect();
        jobs.into_iter().map(|job| job.join().expect("a puzzle failed")).collect()
    });
    println!("{}", pages.join("\n"));
}

fn page((w, h): (usize, usize), level: Level, first: u64) -> String {
    let mut out = String::new();
    let (mut dots, mut fits, mut open, mut most) = (0, 0, 0, 0);
    let mut reasons = [0; REASONS.len()];
    let (mut total, mut slowest) = (Duration::ZERO, Duration::ZERO);
    let began = Instant::now();
    let mut made = 0;
    while made < BOARDS && began.elapsed() < LIMIT {
        let seed = first + made;
        made += 1;
        let start = Instant::now();
        let mut game = Game::new(w, h, level, seed).expect("in range");
        let took = start.elapsed();
        total += took;
        slowest = slowest.max(took);
        dots += game.grid().dots.len();
        for c in (0..w * h).filter(|&c| game.board().owner[c] == NONE) {
            let n = game.fits(c).len();
            fits += n;
            open += 1;
            most = most.max(n);
        }
        if seed == first {
            out += &format!("{}\n", draw(&game));
        }
        while let Some(step) = game.hint() {
            reasons[step.reason as usize] += 1;
            game.claim(step.dot, &[step.square], false);
        }
    }
    let each = |n: usize| n as f64 / made as f64;
    out += &format!("{w}x{h} {level:?}, {made} made: {:.1} dots, {:.1} for a square to choose from, {most} at most\n", each(dots), fits as f64 / open as f64);
    out += &format!("  took {:.1?} on average, {slowest:.1?} at most\n", total / made as u32);
    let steps = REASONS.iter().zip(reasons).map(|(r, n)| format!("{r:?} {:.1}", each(n)));
    out += &format!("  steps: {}\n", steps.collect::<Vec<_>>().join(", "));
    out
}

/// A letter for each galaxy, in capitals where its dot is.
fn draw(game: &Game) -> String {
    let grid = game.grid();
    let letter = |c: usize| {
        let i = game.puzzle().solution[c];
        let letter = (if i < 26 { b'a' + i } else { b'0' + (i - 26) % 10 }) as char;
        if grid.home[i as usize].contains(&c) { letter.to_ascii_uppercase() } else { letter }.to_string()
    };
    (0..grid.h).map(|y| (0..grid.w).map(|x| letter(y * grid.w + x)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}
