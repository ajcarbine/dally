//! How the computer players do against the simple ones, and among themselves:
//! `cargo run --release -p dally-tricks --example match -- 600`

use dally_rng::Rng;
use dally_tricks::cards::*;
use dally_tricks::player::exchange;
use dally_tricks::{Kind, Round, View, simple};
use std::time::Instant;

fn deal(seed: usize) -> [Set; 4] {
    let mut rng = Rng::new(seed as u64);
    let mut deck: [Card; 52] = std::array::from_fn(|i| i as Card);
    for i in (1..52).rev() {
        deck.swap(i, rng.below(i + 1));
    }
    std::array::from_fn(|s| set(&deck[s * 13..][..13]))
}

/// The points one computer player takes among three simple ones.
fn hearts(n: usize) -> [i32; 2] {
    let me = n % 4;
    let hands = deal(n);
    let mut gave = hands.map(simple::pass);
    gave[me] = View::new(me, &Round::new(Kind::Hearts, hands, 0), None, [0; 4], 100).pass(1);
    let mut r = exchange(hands, gave, 1);
    while !r.done() {
        let clever = r.turn() == me;
        let c = if clever { View::new(me, &r, Some(((me + 1) % 4, gave[me])), [0; 4], 100).card() } else { simple::card(&r) };
        r.play(c);
    }
    [r.hearts_result()[me], (r.moon() == Some(me)).into()]
}

/// For one side: its score with extra tricks at their real cost, its bids, bids
/// missed, extra tricks, nils, and nils made. Then the other side's score.
fn spades(n: usize, clever: [bool; 2]) -> [i32; 7] {
    let side = n % 2;
    let is_clever = |s: usize| clever[(s + side) % 2];
    let mut r = Round::new(Kind::Spades, deal(n), n / 2 % 4);
    for i in 0..4 {
        let s = (n / 2 + i) % 4;
        r.bids[s] = if is_clever(s) { View::new(s, &r, None, [0; 4], 500).bid() } else { simple::bid(r.hands[s]) };
    }
    while !r.done() {
        let s = r.turn();
        let c = if is_clever(s) { View::new(s, &r, None, [0; 4], 500).card() } else { simple::card(&r) };
        r.play(c);
    }
    let score = |side| {
        let (score, extra) = r.spades_result(side);
        score - 10 * i32::from(extra)
    };
    let (bid, took) = r.contract(side);
    let nils = [side, side + 2].into_iter().filter(|&s| r.bids[s] == 0);
    let made = nils.clone().filter(|&s| r.tricks[s] == 0).count() as i32;
    [score(side), bid.into(), (took < bid).into(), r.spades_result(side).1.into(), nils.count() as i32, made, score(1 - side)]
}

/// Average over many hands, spread over most of the cores.
fn average<const N: usize>(hands: usize, play: impl Fn(usize) -> [i32; N] + Sync) -> [f64; N] {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).max(1));
    let play = &play;
    let sums = std::thread::scope(|scope| {
        let work = |core: usize| move || (core..hands).step_by(cores).fold([0; N], |sum, n| add(sum, play(n)));
        let threads: Vec<_> = (0..cores).map(|core| scope.spawn(work(core))).collect();
        threads.into_iter().fold([0; N], |sum, t| add(sum, t.join().expect("a hand failed")))
    });
    sums.map(|s| f64::from(s) / hands as f64)
}

fn add<const N: usize>(a: [i32; N], b: [i32; N]) -> [i32; N] {
    std::array::from_fn(|i| a[i] + b[i])
}

fn main() {
    let hands = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(300);
    let start = Instant::now();
    let [points, moons] = average(hands, hearts);
    println!("Hearts: {points:.2} points a hand, where 6.5 is average, and {:.1}% moons", moons * 100.0);
    for (name, clever) in [("Spades, against simple players", [true, false]), ("Spades, among equals", [true, true])] {
        let [us, bid, missed, extra, nils, made, them] = average(hands, |n| spades(n, clever));
        println!(
            "{name}: {us:.1} a hand to {them:.1}. Bids {bid:.1}, misses {:.0}%, takes {extra:.1} extra. Nil in {:.0}% of hands, and makes {:.0}%",
            missed * 100.0, nils * 100.0, 100.0 * made / nils,
        );
    }
    println!("{:.1?}", start.elapsed());
}
