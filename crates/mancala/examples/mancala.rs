//! How each level does against the one below, against a beginner, and how long its moves take:
//! `cargo run --release -p dally-mancala --example mancala -- 1000`

use dally_mancala::{Board, Level, PITS, player};
use dally_rng::Rng;
use std::time::{Duration, Instant};

/// Somebody new: takes a move that goes again or captures half the time, and otherwise any at all.
fn beginner(board: &Board, side: usize, rng: &mut Rng) -> usize {
    let open: Vec<usize> = (0..PITS).filter(|&p| board.stones(side, p) > 0).collect();
    let good = open.iter().copied().find(|&p| board.clone().sow(side, p).is_some_and(|s| s.again || s.captured > 0));
    good.filter(|_| rng.below(2) == 0).unwrap_or_else(|| open[rng.below(open.len())])
}

/// `None` is a beginner.
type Player = Option<Level>;

/// Good players would play the same few games over and over, so each starts with some moves at random.
const OPENING: usize = 3;

fn play(stones: u8, sides: [Player; 2], first: usize, rng: &mut Rng, longest: &mut Duration) -> i32 {
    let (mut board, mut side) = (Board::new(stones), first);
    for _ in 0..OPENING {
        let open: Vec<usize> = (0..PITS).filter(|&p| board.stones(side, p) > 0).collect();
        if !board.sow(side, open[rng.below(open.len())]).unwrap().again {
            side = 1 - side;
        }
    }
    while !board.over() {
        let start = Instant::now();
        let pit = match sides[side] {
            Some(level) => player::choose(&board, side, level, rng),
            None => beginner(&board, side, rng),
        };
        *longest = start.elapsed().max(*longest);
        if !board.sow(side, pit).unwrap().again {
            side = 1 - side;
        }
    }
    i32::from(board.stored(0)) - i32::from(board.stored(1))
}

fn main() {
    let games: usize = std::env::args().nth(1).map_or(400, |n| n.parse().expect("a number of games"));
    let counts = [3, 4, 5, 6];
    // All at once, and printed in order.
    let tables = std::thread::scope(|s| counts.map(|stones| s.spawn(move || table(stones, games))).map(|t| t.join().unwrap()));
    tables.iter().for_each(|t| print!("{t}"));
}

fn table(stones: u8, games: usize) -> String {
    let [beginner, easy, medium, hard] = [None, Some(Level::Easy), Some(Level::Medium), Some(Level::Hard)];
    let name = |p: Player| p.map_or("Beginner".into(), |l| format!("{l:?}"));
    let mut out = format!("{stones} stones\n");
    for (a, b) in [(beginner, easy), (medium, easy), (hard, medium), (hard, hard)] {
        let (mut tally, mut first_won, mut longest) = ([0; 3], 0, Duration::ZERO);
        for n in 0..games {
            // Each opening twice, so both play it from both sides.
            let lead = play(stones, [a, b], n % 2, &mut Rng::new(n as u64 / 2), &mut longest);
            tally[(1 - lead.signum()) as usize] += 1;
            first_won += usize::from(lead != 0 && (lead < 0) == (n % 2 == 1));
        }
        let share = |n: usize| 100.0 * n as f32 / games as f32;
        let [won, drew, lost] = tally.map(share);
        out += &format!("  {:8} v {:8} won {won:4.1}%  drew {drew:4.1}%  lost {lost:4.1}%  first won {:4.1}%  longest {longest:?}\n", name(a), name(b), share(first_won));
    }
    out
}
