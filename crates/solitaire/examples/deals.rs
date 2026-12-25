//! How long each game takes to deal, which includes finding a way to win it.
//! Run with `cargo run --release -p dally-solitaire --example deals`.

use dally_solitaire::{Game, Kind};
use std::time::Instant;

fn main() {
    const DEALS: u64 = 100;
    for kind in Kind::ALL {
        let mut times: Vec<f64> = (0..DEALS)
            .map(|seed| {
                let start = Instant::now();
                Game::new(kind, seed);
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / DEALS as f64;
        println!("{kind:?}: {mean:.1} ms on average, {:.1} ms at worst", times[DEALS as usize - 1]);
    }
}
