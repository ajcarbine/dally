//! Prints where a held ball goes when it's let roll and then flipped, how far each
//! launch gets, and how long balls last, to judge the feel by numbers.
//!
//! `cargo run --release -p dally-pinball --example shots`

use dally_pinball::{Event, Game, Side, HEIGHT};
use dally_rng::Rng;
use std::thread;

const MS: f64 = 0.001;

fn main() {
    println!("wait ms | from x | angle from straight up | speed | gets up to y");
    for wait in (200..860).step_by(30) {
        let mut g = Game::new(1);
        g.flip(Side::Left, true);
        g.advance(0.2);
        g.place((2.4, 14.3), (0.0, 0.0));
        for _ in 0..3000 {
            g.advance(MS);
        }
        g.flip(Side::Left, false);
        for _ in 0..wait {
            g.advance(MS);
        }
        let x = g.ball().0;
        g.flip(Side::Left, true);
        for _ in 0..75 {
            g.advance(MS);
        }
        let (vx, vy) = g.velocity();
        let mut top = HEIGHT;
        for _ in 0..1500 {
            g.advance(MS);
            top = top.min(g.ball().1);
        }
        println!("{wait:7} | {x:6.2} | {:6.1} | {:5.1} | {top:5.1}", vx.atan2(-vy).to_degrees(), vx.hypot(vy));
    }

    println!("\npull | gets up to y | first hit");
    for pull in 0..=10 {
        let mut g = Game::new(1);
        g.launch(pull as f64 / 10.0);
        let (mut top, mut first) = (HEIGHT, None);
        for _ in 0..4000 {
            let events = g.advance(MS);
            top = top.min(g.ball().1);
            first = first.or(events.into_iter().find(|e| !matches!(e, Event::Knock(_))));
            if g.waiting() || first.is_some() {
                break;
            }
        }
        println!("{:4.1} | {top:5.1} | {first:?} at {:.1?}", pull as f64 / 10.0, g.ball());
    }

    let players = [("no flipping", 0), ("flips when it's close", 1), ("now and then late", 2)];
    let runs: Vec<_> = players.into_iter().map(|p| (p.0, (0..WORKERS).map(|w| thread::spawn(move || play(p.1, w))).collect::<Vec<_>>())).collect();
    for (name, workers) in runs {
        let mut balls: Vec<(f64, u32, u32)> = workers.into_iter().flat_map(|w| w.join().unwrap()).collect();
        balls.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = balls.len();
        let at = |share: usize| balls[n * share / 100].0;
        let each = |count: fn(&(f64, u32, u32)) -> u32| balls.iter().map(count).sum::<u32>() as f64 / n as f64;
        println!("\n{name}: seconds a ball lasts, at 10%, 50%, and 90%: {:.1} {:.1} {:.1}", at(10), at(50), at(90));
        println!("  each ball hits {:.1} bumpers and {:.1} slings", each(|b| b.1), each(|b| b.2));
    }
}

const WORKERS: u64 = 4;
const BALLS: u64 = 50;

/// How long each ball lasted, and how many bumpers and slings it hit.
fn play(skill: u8, worker: u64) -> Vec<(f64, u32, u32)> {
    let mut rng = Rng::new(worker);
    let ball = |seed| {
        let mut g = Game::new(seed);
        g.launch(rng.below(1001) as f64 / 1000.0);
        let (mut time, mut bumps, mut slings, mut late) = (0.0, 0, 0, 0);
        while time < 180.0 {
            time += 0.01;
            late -= 1;
            if skill > 0 {
                let (x, y) = g.ball();
                let near = y > 14.9 && y < 16.6 && g.velocity().1 > -1.0;
                if near && skill == 2 && late < -40 {
                    late = rng.below(9) as i32;
                }
                let go = near && (skill == 1 || late <= 0);
                g.flip(Side::Left, go && (2.9..4.6).contains(&x));
                g.flip(Side::Right, go && (4.6..6.3).contains(&x));
            }
            for e in g.advance(0.01) {
                match e {
                    Event::Lost => return (time, bumps, slings),
                    Event::Bumper(_) => bumps += 1,
                    Event::Sling(_) => slings += 1,
                    Event::Knock(_) => {}
                }
            }
            // It didn't make it out of the lane.
            if g.waiting() {
                g.launch(1.0);
            }
        }
        (time, bumps, slings)
    };
    (worker * BALLS..(worker + 1) * BALLS).map(ball).collect()
}
