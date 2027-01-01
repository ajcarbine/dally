//! Shows a board for each level, with a star for each layer over a square, and how many swaps different
//! ways of playing take to uncover it all. Then it plays some endless games at random. Pass the first seed.
//!
//!     cargo run --release -p dally-tumble --example tumble -- 1

use dally_rng::Rng;
use dally_tumble::{Game, Level, Spot, Swap, LEVELS};

/// Games for each way of playing.
const GAMES: u64 = 400;
const ENDLESS: u64 = 60;
/// The most swaps in an endless game.
const MOST: usize = 3000;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    std::thread::scope(|threads| {
        let pages = LEVELS.map(|level| threads.spawn(move || page(level, first)));
        pages.into_iter().for_each(|page| println!("{}", page.join().unwrap()));
    });
}

/// The best of a few swaps picked at random, going by what's on the board.
fn choose(game: &Game, picks: usize, rng: &mut Rng) -> Option<Swap> {
    let swaps: Vec<Swap> = game.board().swaps().collect();
    let some = (0..if swaps.is_empty() { 0 } else { picks }).map(|_| swaps[rng.below(swaps.len())]);
    some.max_by_key(|&swap| game.board().value(swap, game.setup()))
}

/// Play until it's over, or for that many swaps. Returns how many it took.
fn play(game: &mut Game, picks: usize, most: usize, rng: &mut Rng) -> usize {
    let swaps = (0..most).take_while(|_| !game.won() && choose(game, picks, rng).is_some_and(|s| game.swap(s.at, s.other())));
    swaps.count()
}

fn page(level: Level, first: u64) -> String {
    let mut rng = Rng::new(first);
    let (w, h) = level.size();
    let game = Game::new(level, first);
    let mut out = format!("{level:?}, {w} by {h}, {} colors\n", level.colors(false));
    for y in (0..h).rev() {
        out += &(0..w).map(|x| {
            let at = Spot { x: x as u8, y: y as u8 };
            format!("{}{} ", game.board().color(at), ["  ", "* ", "**"][game.board().layers(at) as usize])
        }).collect::<String>();
        out += "\n";
    }
    for picks in [1, 4, 30] {
        let mut wins = Vec::new();
        for seed in first..first + GAMES {
            let mut game = Game::new(level, seed);
            let swaps = play(&mut game, picks, usize::MAX, &mut rng);
            if game.won() {
                wins.push(swaps);
            }
        }
        wins.sort();
        let at = |percent: usize| wins[wins.len() * percent / 100];
        let won = 100.0 * wins.len() as f64 / GAMES as f64;
        out += &format!("  the best of {picks:2} swaps: {won:.1}% won, in {} swaps, or {} to {} for most\n", at(50), at(10), at(90));
    }
    let mut lengths: Vec<usize> = (first..first + ENDLESS).map(|seed| play(&mut Game::endless(level, seed), 1, MOST, &mut rng)).collect();
    lengths.sort();
    let ended = lengths.iter().filter(|&&n| n < MOST).count();
    let half = lengths[lengths.len() / 2];
    out + &format!("  endless: {ended} of {ENDLESS} ended within {MOST} random swaps, half of all by {half}\n")
}
