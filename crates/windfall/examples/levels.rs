//! Compares the levels, by following the hints on a few hundred boards of each. Then it does the same
//! for a few endless games:
//!
//!     cargo run --release -p dally-windfall --example levels -- [how many]

use dally_rng::Rng;
use dally_windfall::Game;

/// The most degrees off the hint an unsteady player's shots are.
const OFF: f64 = 4.0;
/// Endless games for each level, and the most shots in one.
const ENDLESS: (u64, usize) = (24, 400);

fn main() {
    levels();
    // Side by side, since these aren't timed.
    std::thread::scope(|threads| {
        for level in 0..3 {
            threads.spawn(move || endless(level));
        }
    });
}

fn endless(level: u8) {
    let mut rng = Rng::new(5);
    let (games, most) = ENDLESS;
    let mut shots: Vec<usize> = (0..games)
        .map(|seed| {
            let mut g = Game::endless(level, seed);
            let fired = (0..most).take_while(|_| {
                let Some(h) = g.hint() else { return false };
                g.follow(&h);
                let lean = (rng.below(2001) as f64 / 1000.0 - 1.0) * OFF;
                g.shoot(h.degrees + lean).or_else(|| g.shoot(h.degrees)).is_some()
            });
            fired.count()
        })
        .collect();
    shots.sort();
    let ended = shots.iter().filter(|&&n| n < most).count();
    println!("level {level}, endless, {OFF}° off: {ended} of {games} ended within {most} shots, half of all by {}", shots[shots.len() / 2]);
}

fn levels() {
    let boards: u64 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(300);
    for level in 0..3 {
        for off in [0.0, OFF] {
            let mut rng = Rng::new(1);
            let mut shots = Vec::new();
            let mut points = Vec::new();
            let (mut fired, mut missed, mut gone, mut big, mut powers) = (0, 0, 0, 0, 0);
            for seed in 0..boards {
                let mut g = Game::new(level, seed);
                let mut n = 0;
                while !g.solved() && !g.stuck() && n < 400 {
                    let h = g.hint().expect("a board with bubbles has a hint");
                    g.follow(&h);
                    let lean = (rng.below(2001) as f64 / 1000.0 - 1.0) * off;
                    powers += (h.power != 0) as usize;
                    // Off the hint, there might be no room.
                    let Some(out) = g.shoot(h.degrees + lean).or_else(|| g.shoot(h.degrees)) else { break };
                    n += 1;
                    fired += 1;
                    missed += out.cleared.is_empty() as usize;
                    gone += out.cleared.len();
                    big += (out.cleared.len() >= 8) as usize;
                }
                if g.solved() {
                    shots.push(n);
                    points.push(g.points());
                }
            }
            shots.sort();
            points.sort();
            let middle = |v: &[u32]| v.get(v.len() / 2).copied().unwrap_or(0);
            println!(
                "level {level}, {off}° off: cleared {:.0}%, {} shots ({} at 90%), {:.0}% pop nothing, {:.1} a pop, {:.1} big ones a board, {:.1} power-ups used, {} points",
                100.0 * shots.len() as f64 / boards as f64,
                middle(&shots),
                shots.get(shots.len() * 9 / 10).unwrap_or(&0),
                100.0 * missed as f64 / fired as f64,
                gone as f64 / (fired - missed) as f64,
                big as f64 / boards as f64,
                powers as f64 / boards as f64,
                middle(&points),
            );
        }
    }
}
