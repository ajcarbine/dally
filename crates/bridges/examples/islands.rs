//! Shows a few puzzles of each kind, and how they come out on average. Pass the first seed.
//!
//!     cargo run --release -p dally-bridges --example islands -- 1

use dally_bridges::solver::REASONS;
use dally_bridges::{Game, LEVELS};
use std::time::{Duration, Instant};

/// It stops at this many of each kind, or after this long.
const BOARDS: u64 = 100;
const LIMIT: Duration = Duration::from_secs(4);

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let kinds: Vec<_> = [(7, 7), (8, 11), (10, 14)].into_iter().flat_map(|size| LEVELS.map(|level| (size, level))).collect();
    let pages: Vec<String> = std::thread::scope(|scope| {
        let jobs: Vec<_> = kinds.iter().map(|&(size, level)| scope.spawn(move || page(size, level, first))).collect();
        jobs.into_iter().map(|job| job.join().expect("a puzzle failed")).collect()
    });
    println!("{}", pages.join("\n"));
}

fn page((w, h): (usize, usize), level: dally_bridges::Level, first: u64) -> String {
    let mut out = String::new();
    let (mut islands, mut ways, mut bridges, mut reasons) = (0, 0, 0, [0; REASONS.len()]);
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
        islands += game.grid().islands.len();
        ways += game.grid().ways.len();
        bridges += game.puzzle().solution.iter().filter(|&&n| n > 0).count();
        if seed == first {
            out += &format!("{}\n", draw(&game));
        }
        while let Some(step) = game.hint() {
            reasons[step.reason as usize] += 1;
            game.fill(&step.ways);
        }
    }
    let each = |n: usize| n as f64 / made as f64;
    out += &format!("{w}x{h} {level:?}, {made} made: {:.1} islands, {:.1} ways, {:.1} with bridges\n", each(islands), each(ways), each(bridges));
    out += &format!("  took {:.1?} on average, {slowest:.1?} at most\n", total / made as u32);
    let steps = REASONS.iter().zip(reasons).map(|(r, n)| format!("{r:?} {:.1}", each(n)));
    out += &format!("  steps: {}\n", steps.collect::<Vec<_>>().join(", "));
    out
}

fn draw(game: &Game) -> String {
    let grid = game.grid();
    let mut squares = vec![vec!['.'; grid.w]; grid.h];
    for (way, &n) in grid.ways.iter().zip(&game.puzzle().solution).filter(|(_, n)| **n > 0) {
        let [a, b] = way.ends.map(|i| grid.islands[i]);
        if a.y == b.y {
            squares[a.y][a.x + 1..b.x].fill(if n == 1 { '-' } else { '=' });
        } else {
            squares[a.y + 1..b.y].iter_mut().for_each(|row| row[a.x] = if n == 1 { '|' } else { '"' });
        }
    }
    grid.islands.iter().for_each(|i| squares[i.y][i.x] = (b'0' + i.number) as char);
    squares.iter().map(|row| row.iter().map(char::to_string).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}
