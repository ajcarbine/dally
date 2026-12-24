//! Draws every shape, and plays each at random to see how often it clears and
//! how well the solver copes with where that leads. Pass the first seed.
//!
//!     cargo run --release -p dally-mahjong --example shapes -- 1

use dally_mahjong::game::LIMIT;
use dally_mahjong::solver::{solve, Outcome};
use dally_mahjong::{deal, shapes, Game, Level, Shape, Spot, Stack};
use dally_rng::Rng;
use std::thread;
use std::time::{Duration, Instant};

const GAMES: usize = 200;

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let threads = thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    for shape in shapes() {
        println!("{}", draw(shape));
        for level in Level::ALL.into_iter().filter(|&l| l >= Level::lowest(shape.spots.len())) {
            let tally = thread::scope(|s| {
                let share = |t: usize| (t..GAMES).step_by(threads).map(move |n| play(shape, level, seed + n as u64));
                let parts: Vec<_> = (0..threads).map(|t| s.spawn(move || share(t).fold(Tally::default(), Tally::plus))).collect();
                parts.into_iter().map(|p| p.join().unwrap()).fold(Tally::default(), Tally::plus)
            });
            let Tally { cleared, solved, lost, unknown, slowest, total } = tally;
            println!(
                "  {level:?}: {}% cleared at random; {solved} positions clear, {lost} can't, {unknown} unknown; {:.0?} each, {slowest:.0?} at most",
                cleared * 100 / GAMES,
                total / (solved + lost + unknown),
            );
        }
    }
}

#[derive(Default)]
struct Tally {
    cleared: usize,
    solved: u32,
    lost: u32,
    unknown: u32,
    slowest: Duration,
    total: Duration,
}

impl Tally {
    fn plus(self, other: Tally) -> Tally {
        Tally {
            cleared: self.cleared + other.cleared,
            solved: self.solved + other.solved,
            lost: self.lost + other.lost,
            unknown: self.unknown + other.unknown,
            slowest: self.slowest.max(other.slowest),
            total: self.total + other.total,
        }
    }
}

/// Match at random until nothing can go, solving each position on the way.
fn play(shape: &Shape, level: Level, seed: u64) -> Tally {
    let stack = Stack::new(&shape.spots);
    let mut game = Game::new(shape, level, seed);
    let mut rng = Rng::new(!seed);
    let kinds: Vec<usize> = game.faces().iter().map(|&f| deal::kind(f)).collect();
    let mut tally = Tally::default();
    while let moves @ [_, ..] = &game.moves()[..] {
        let [a, b] = moves[rng.below(moves.len())].tiles();
        game.play(a, b);
        let start = Instant::now();
        match solve(&stack, &kinds, *game.left(), LIMIT) {
            Outcome::Clears(_) => tally.solved += 1,
            Outcome::Stuck => tally.lost += 1,
            Outcome::Unknown => tally.unknown += 1,
        }
        let took = start.elapsed();
        tally.slowest = tally.slowest.max(took);
        tally.total += took;
    }
    tally.cleared = game.won() as usize;
    tally
}

/// Each tile is two characters by two, showing its layer.
fn draw(shape: &Shape) -> String {
    let (w, h) = shape.spots.iter().fold((0, 0), |(w, h), s| (w.max(s.x + 2), h.max(s.y + 2)));
    let square = |x: u8, y: u8| {
        let on = |s: &&Spot| (s.x..s.x + 2).contains(&x) && (s.y..s.y + 2).contains(&y);
        shape.spots.iter().filter(on).map(|s| s.z).max().map_or(" ".into(), |z| (z + 1).to_string())
    };
    let rows = (0..h).map(|y| format!("\n  {}", (0..w).map(|x| square(x, y)).collect::<String>()));
    let size = format!("{}: {} tiles, {} by {}", shape.name, shape.spots.len(), w as f32 / 2.0, h as f32 / 2.0);
    size + &rows.collect::<String>()
}
