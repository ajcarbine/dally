//! Prints where a held ball goes when it's let roll and then flipped, how far each
//! launch gets, and how a few simulated players do, to judge the feel by numbers.
//!
//! `cargo run --release -p dally-pinball --example shots`, and then a table's number:
//! 0 is the plain one, 1 is the forge, 2 is the reef, and 3 is the kitchen. After that, `aim` leaves out
//! the players, which take most of the time, and `play` leaves out everything else.

use dally_pinball::{Event, Game, Side, What, FORGE, HEIGHT};
use dally_rng::Rng;
use std::thread;

const MS: f64 = 0.001;

/// What the ball hits first, for `seconds` or until it's back at the flippers.
fn first_hits(g: &mut Game, seconds: f64) -> (f64, String) {
    let (mut top, mut hits) = (HEIGHT, String::new());
    for _ in 0..(seconds / MS) as usize {
        for e in g.advance(MS).iter().filter(|e| !matches!(e.what, What::Knock | What::Spin)) {
            hits += &format!("{:?} {}  ", e.what, e.which);
        }
        top = top.min(g.ball().1);
        if g.waiting() || g.in_hole().is_some() || (g.ball().1 > 14.5 && g.velocity().1 > 0.0) {
            break;
        }
    }
    (top, hits)
}

fn main() {
    let table = std::env::args().nth(1).map_or(FORGE, |n| n.parse().expect("a table's number"));
    let only = std::env::args().nth(2);
    if only.as_deref() != Some("play") {
        aim(table, Side::Left, 2.4);
        aim(table, Side::Right, 6.8);
        launches(table);
    }
    if only.as_deref() != Some("aim") {
        players(table);
    }
}

fn aim(table: usize, side: Side, from: f64) {
    println!("\n{side:?}: wait ms | from x | angle from straight up | speed | gets up to y | hits");
    for wait in (470..800).step_by(10) {
        let mut g = Game::new(table, 1);
        g.flip(side, true);
        g.advance(0.2);
        g.place((from, 14.3), (0.0, 0.0));
        for _ in 0..3000 {
            g.advance(MS);
        }
        g.flip(side, false);
        for _ in 0..wait {
            g.advance(MS);
        }
        let x = g.ball().0;
        g.flip(side, true);
        for _ in 0..75 {
            g.advance(MS);
        }
        let (vx, vy) = g.velocity();
        let (top, hits) = first_hits(&mut g, 2.5);
        println!("{wait:7} | {x:6.2} | {:6.1} | {:5.1} | {top:5.1} | {hits}", vx.atan2(-vy).to_degrees(), vx.hypot(vy));
    }

}

fn launches(table: usize) {
    println!("\npull | gets up to y | hits");
    for pull in 0..=20 {
        let mut g = Game::new(table, 1);
        g.launch(f64::from(pull) / 20.0);
        let (top, hits) = first_hits(&mut g, 4.0);
        println!("{:4.2} | {top:5.1} | {hits}", f64::from(pull) / 20.0);
    }

}

fn players(table: usize) {
    let players = [("no flipping", 0), ("flips when it's close", 1), ("now and then late", 2), ("catches it, then shoots", 3)];
    let runs: Vec<_> = players.into_iter().map(|p| (p.0, (0..WORKERS).map(|w| thread::spawn(move || play(table, p.1, w))).collect::<Vec<_>>())).collect();
    for (name, workers) in runs {
        let mut games: Vec<Played> = workers.into_iter().flat_map(|w| w.join().unwrap()).collect();
        let n = games.len();
        let mut middle = |of: fn(&Played) -> f64| {
            games.sort_by(|a, b| of(a).total_cmp(&of(b)));
            [10, 50, 90].map(|share| of(&games[n * share / 100]))
        };
        let [a, b, c] = middle(|g| g.seconds);
        println!("\n{name}: a game's seconds in play, at 10%, 50%, and 90%: {a:.0} {b:.0} {c:.0}");
        let [a, b, c] = middle(|g| g.points);
        println!("  points: {a:.0} {b:.0} {c:.0}");
        let [a, b, c] = middle(|g| g.run);
        println!("  longest run: {a} {b} {c}");
        print!("  each game:");
        for what in ALL {
            let count: usize = games.iter().map(|g| g.events.iter().filter(|&&e| e == what).count()).sum();
            print!(" {what:?} {:.1}", count as f64 / n as f64);
        }
        println!();
    }
}

const ALL: [What; 24] = [
    What::Bumper, What::Sling, What::Light, What::Hot, What::Drop, What::Bank, What::Spin, What::Lane, What::Roll, What::Set,
    What::Caught, What::Climb, What::Ramp, What::Blown, What::Step, What::Job, What::Extra, What::Returned, What::Lost, What::Cooled, What::Splash, What::Chop, What::Chopped, What::Cleared,
];
const WORKERS: u64 = 3;
const GAMES: u64 = 25;

struct Played {
    seconds: f64,
    points: f64,
    run: f64,
    events: Vec<What>,
}

fn play(table: usize, skill: u8, worker: u64) -> Vec<Played> {
    (worker * GAMES..(worker + 1) * GAMES).map(|seed| one(table, skill, seed)).collect()
}

fn one(table: usize, skill: u8, seed: u64) -> Played {
    let mut rng = Rng::new(seed ^ 0x5eed);
    let mut g = Game::new(table, seed);
    let (mut time, mut events, mut late, mut held, mut roll) = (0.0, Vec::new(), 0, 0.0, 0.0);
    while time < 1200.0 && !g.over() {
        if g.waiting() {
            g.launch(0.4 + rng.below(601) as f64 / 1000.0);
            (held, roll) = (0.0, 0.0);
        }
        time += 0.01;
        late -= 1;
        let (x, y) = g.ball();
        let near = y > 14.9 && y < 16.6 && g.velocity().1 > -1.0;
        if near && skill == 2 && late < -40 {
            late = rng.below(9) as i32;
        }
        let slow = g.velocity().0.hypot(g.velocity().1);
        let side = if x < 4.6 { Side::Left } else { Side::Right };
        let mut go = near && skill > 0 && (skill != 2 || late <= 0) && (2.9..6.3).contains(&x);
        if skill == 3 {
            // Hold a ball that's slow enough until it settles. Then let it roll for a while, and flip.
            if roll > 0.0 {
                roll -= 0.01;
                go = roll <= 0.0;
            } else if y > 13.5 && y < 16.0 && (1.6..7.6).contains(&x) && slow < 9.0 {
                go = true;
                held = if slow < 0.3 { held + 0.01 } else { 0.0 };
                if held > 0.1 {
                    (go, held) = (false, 0.0);
                    roll = 0.56 + rng.below(17) as f64 / 100.0;
                }
            }
        }
        g.flip(Side::Left, go && side == Side::Left);
        g.flip(Side::Right, go && side == Side::Right);
        events.extend(g.advance(0.01).iter().map(|e: &Event| e.what));
    }
    Played { seconds: time, points: g.tally().points.into(), run: g.tally().best_run.into(), events }
}
