//! How each level does against the simple players, and against the level below:
//! `cargo run --release -p dally-tricks --example match -- 600`
//! Add `hearts` or `spades` for just one of them.

use dally_rng::Rng;
use dally_tricks::cards::*;
use dally_tricks::player::exchange;
use dally_tricks::{Kind, Level, Round, View, simple};
use std::time::Instant;

fn deal(seed: usize) -> [Set; 4] {
    let mut rng = Rng::new(seed as u64);
    let mut deck: [Card; 52] = std::array::from_fn(|i| i as Card);
    for i in (1..52).rev() {
        deck.swap(i, rng.below(i + 1));
    }
    std::array::from_fn(|s| set(&deck[s * 13..][..13]))
}

/// Who's in a seat: a computer player, or one that follows the simple rules.
type Player = Option<Level>;

/// The points one player takes among three others.
fn hearts(n: usize, one: Player, others: Player) -> [i32; 2] {
    let me = n % 4;
    let who = |s: usize| if s == me { one } else { others };
    let hands = deal(n);
    let before = Round::new(Kind::Hearts, hands, 0);
    let gave = std::array::from_fn(|s| match who(s) {
        Some(level) => View::new(s, &before, None, [0; 4], 100).pass(level, 1),
        None => simple::pass(hands[s]),
    });
    let mut r = exchange(hands, gave, 1);
    while !r.done() {
        let s = r.turn();
        r.play(match who(s) {
            Some(level) => View::new(s, &r, Some(((s + 1) % 4, gave[s])), [0; 4], 100).card(level),
            None => simple::card(&r),
        });
    }
    [r.hearts_result()[me], (r.moon() == Some(me)).into()]
}

/// For one side: its score with extra tricks at their real cost, its bids, bids
/// missed, extra tricks, nils, and nils made. Then the other side's score.
fn spades(n: usize, sides: [Player; 2]) -> [i32; 7] {
    let side = n % 2;
    let who = |s: usize| sides[(s + side) % 2];
    let mut r = Round::new(Kind::Spades, deal(n), n / 2 % 4);
    for i in 0..4 {
        let s = (n / 2 + i) % 4;
        r.bids[s] = match who(s) {
            Some(level) => View::new(s, &r, None, [0; 4], 500).bid(level),
            None => simple::bid(r.hands[s]),
        };
    }
    while !r.done() {
        let s = r.turn();
        r.play(match who(s) {
            Some(level) => View::new(s, &r, None, [0; 4], 500).card(level),
            None => simple::card(&r),
        });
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
    let only = std::env::args().nth(2);
    let wanted = |game: &str| only.as_deref().is_none_or(|o| o == game);
    let start = Instant::now();
    use Level::*;
    let name = |p: Player| p.map_or("simple".into(), |level| format!("{level:?}"));
    let pairs = [(Some(Easy), None), (Some(Medium), None), (Some(Hard), None), (Some(Medium), Some(Easy)), (Some(Hard), Some(Medium)), (Some(Hard), Some(Hard))];
    println!("Hearts: points a hand for one player among three others, where 6.5 is average");
    for (one, others) in pairs.into_iter().filter(|_| wanted("hearts")) {
        let [points, moons] = average(hands, |n| hearts(n, one, others));
        println!("  {:6} among {:6}  {points:.2}, and {:.1}% moons", name(one), name(others), moons * 100.0);
    }
    println!("Spades: points a hand for one side against the other");
    for (us, them) in pairs.into_iter().chain([(Some(Easy), Some(Easy)), (Some(Medium), Some(Medium))]).filter(|_| wanted("spades")) {
        let [ours, bid, missed, extra, nils, made, theirs] = average(hands, |n| spades(n, [us, them]));
        println!(
            "  {:6} against {:6}  {ours:.1} to {theirs:.1}. Bids {bid:.1}, misses {:.0}%, takes {extra:.1} extra. Nil in {:.0}% of hands, and makes {:.0}%",
            name(us), name(them), missed * 100.0, nils * 100.0, 100.0 * made / nils.max(f64::MIN_POSITIVE),
        );
    }
    println!("{:.1?}", start.elapsed());
}
