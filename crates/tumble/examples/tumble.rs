//! Shows a board for each level, how long they take to make, and how often different ways of
//! playing reach the goal. Then it plays some endless games at random. Pass the first seed.
//!
//!     cargo run --release -p dally-tumble --example tumble -- 1

use dally_rng::Rng;
use dally_tumble::{play, Game, Level, Spot, LEVELS};
use std::time::{Duration, Instant};

const BOARDS: u64 = 60;
/// Games played on each, for each way of playing.
const GAMES: usize = 20;

fn main() {
    let first: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    // One at a time, so the times are fair.
    LEVELS.iter().for_each(|&level| println!("{}", page(level, first)));
    LEVELS.iter().for_each(|&level| println!("{}", endless(level, first)));
}

/// How long endless games last.
fn endless(level: Level, first: u64) -> String {
    const MOST: usize = 3000;
    let mut rng = Rng::new(first);
    let mut lengths: Vec<usize> = (first..first + BOARDS)
        .map(|seed| {
            let mut game = Game::endless(level, seed);
            let swaps = (0..MOST).take_while(|_| {
                let swaps: Vec<_> = game.board().swaps().collect();
                !swaps.is_empty() && {
                    let swap = swaps[rng.below(swaps.len())];
                    game.swap(swap.at, swap.other())
                }
            });
            swaps.count()
        })
        .collect();
    lengths.sort();
    let ended = lengths.iter().filter(|&&n| n < MOST).count();
    format!("{level:?}, endless: {ended} of {BOARDS} ended within {MOST} random swaps, half of all by {}", lengths[lengths.len() / 2])
}

fn page(level: Level, first: u64) -> String {
    let mut rng = Rng::new(first);
    let (mut times, mut goals, mut hinted) = (Vec::new(), Vec::new(), 0);
    let (mut back, mut hint) = (Duration::ZERO, Duration::ZERO);
    let (mut lost, mut found) = (0, 0);
    // How many swaps each way of playing looks at, and how often it wins.
    let mut players = [(1, 0), (3, 0), (12, 0)];
    let mut early = 0;
    for seed in first..first + BOARDS {
        let start = Instant::now();
        let mut game = Game::new(level, seed);
        times.push(start.elapsed());
        goals.push(game.goal());
        for (picks, wins) in &mut players {
            for _ in 0..GAMES {
                let end = play(game.board(), game.setup(), *picks, &mut rng);
                *wins += (end.points() >= game.goal()) as usize;
                early += (*picks == 1 && end.waiting(game.setup()) > 0) as usize;
            }
        }
        let mut other = game.clone();
        while let Some(swap) = other.hint() {
            other.swap(swap.at, swap.other());
            hinted += 1;
        }
        // Swap at random until it's over, asking for a hint half way.
        let mut asked = false;
        while !game.won() && !game.lost() {
            if !asked && game.waiting() < game.setup().supply.len() / 2 {
                asked = true;
                let start = Instant::now();
                found += game.clone().hint().is_some() as usize;
                hint = hint.max(start.elapsed());
            }
            let swaps: Vec<_> = game.board().swaps().collect();
            let swap = swaps[rng.below(swaps.len())];
            game.swap(swap.at, swap.other());
        }
        if game.lost() {
            lost += 1;
            let start = Instant::now();
            game.rewind();
            back = back.max(start.elapsed());
        }
    }
    times.sort();
    goals.sort();
    let n = BOARDS as usize;
    let (w, h) = level.size();
    let game = Game::new(level, first);
    let rows = (0..h).rev().map(|y| (0..w).map(|x| format!("{} ", game.board().color(Spot { x: x as u8, y: y as u8 }))).collect::<String>() + "\n");
    let rate = |wins: usize| 100 * wins / (n * GAMES);
    format!(
        "{level:?}, {w} by {h}, {} colors, {} tiles in all\n{}  the goal is {} to {}, and takes {} swaps with hints\n  \
         it's reached by swapping at random {}% of the time, by the best of 3 {}%, and by the best of 12 {}%\n  \
         random play runs out of swaps with tiles still waiting {}% of the time\n  \
         takes {:.1?} on average and {:.1?} at most, {hint:.1?} at most for a hint, and {back:.1?} at most to go back\n  \
         half way through random play there's a hint {found} times of {n}, and {lost} of those games were lost\n",
        level.colors(),
        level.tiles(),
        rows.collect::<String>(),
        goals[0],
        goals[n - 1],
        hinted / n,
        rate(players[0].1),
        rate(players[1].1),
        rate(players[2].1),
        rate(early),
        times.iter().sum::<Duration>() / BOARDS as u32,
        times[n - 1],
    )
}
