//! Prints where a held ball goes when it's let roll and then flipped, how far each
//! launch gets, and how a few simulated players do, to judge the feel by numbers.
//!
//! `cargo run --release -p dally-pinball --example shots`, and then a table's number:
//! 0 is the plain one, 1 is the forge, 2 is the reef, 3 is the kitchen, 4 is the mine,
//! 5 is the fair, and 6 is the arcade. After that, `aim` leaves out the players, which take most of the
//! time, and `play` leaves out everything else.

use dally_pinball::{Game, InPlay, Side, What, FORGE, HEIGHT};
use dally_rng::Rng;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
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
    let each = std::env::args().nth(3).map_or(GAMES, |n| n.parse().expect("how many games"));
    let players = [("no flipping", 0), ("flips when it's close", 1), ("now and then late", 2), ("catches it, then shoots", 3)];
    // Whoever is free takes the next game, since some last far longer than others.
    let next = AtomicU64::new(0);
    let played = Mutex::new(Vec::new());
    thread::scope(|all| {
        for _ in 0..thread::available_parallelism().map_or(4, |n| n.get()) {
            all.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(_, skill)) = players.get((n / each) as usize) else { return };
                let game = one(table, skill, n % each);
                played.lock().unwrap().push((skill, game));
            });
        }
    });
    let mut played = played.into_inner().unwrap();
    for (name, skill) in players {
        let mut games: Vec<Played> = played.extract_if(.., |p| p.0 == skill).map(|p| p.1).collect();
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
        let all = |of: fn(&Played) -> f64| games.iter().map(of).sum::<f64>();
        if all(|g| g.within) > 0.0 {
            println!("  in the little machine: {:.0}% of the time, and {:.0}% of the points", 100.0 * all(|g| g.within) / all(|g| g.seconds), 100.0 * all(|g| g.inner) / all(|g| g.points));
        }
        print!("  each game:");
        for what in ALL {
            let count: usize = games.iter().map(|g| g.events.iter().filter(|&&e| e == what).count()).sum();
            print!(" {what:?} {:.1}", count as f64 / n as f64);
        }
        println!();
    }
}

const ALL: [What; 33] = [
    What::Bumper, What::Sling, What::Light, What::Hot, What::Drop, What::Bank, What::Spin, What::Lane, What::Roll, What::Set,
    What::Caught, What::Climb, What::Ramp, What::Blown, What::Step, What::Job, What::Extra, What::Returned, What::Lost, What::Cooled, What::Splash, What::Chop, What::Chopped, What::Cleared,
    What::Crack, What::Open, What::Crystal, What::Gone, What::Ride, What::Around, What::Dive, What::Surface, What::Loop,
];
/// How many games each of them plays, unless there's another number at the end.
const GAMES: u64 = 75;

struct Played {
    /// Seconds in the little machine, and points from there.
    within: f64,
    inner: f64,
    seconds: f64,
    points: f64,
    run: f64,
    events: Vec<What>,
}

fn one(table: usize, skill: u8, seed: u64) -> Played {
    let mut rng = Rng::new(seed ^ 0x5eed);
    let mut g = Game::new(table, seed);
    let mut inner = 0.0;
    let (mut time, mut within, mut events, mut late, mut held, mut roll) = (0.0, 0.0, Vec::new(), 0, 0.0, 0.0);
    while time < 1200.0 && !g.over() {
        if g.waiting() {
            g.launch(0.4 + rng.below(601) as f64 / 1000.0);
            (held, roll) = (0.0, 0.0);
        }
        time += 0.01;
        late -= 1;
        let inside = g.small().filter(|_| g.inside());
        // The flippers in the little machine are this much farther over.
        let over_by = if inside.is_some() { 0.4 } else { 0.0 };
        within += 0.01 * f64::from(u8::from(inside.is_some()));
        let mut balls: Vec<InPlay> = inside.unwrap_or(&g).in_play().collect();
        balls.iter_mut().for_each(|b| b.at.0 -= over_by);
        let near = |b: &InPlay| b.at.1 > 14.9 && b.at.1 < 16.6 && b.velocity.1 > -1.0;
        let over = |side: Side| {
            let reach = if side == Side::Left { 2.9..4.6 } else { 4.6..6.3 };
            balls.iter().any(|b| near(b) && reach.contains(&b.at.0))
        };
        if balls.iter().any(near) && skill == 2 && late < -40 {
            late = rng.below(9) as i32;
        }
        let ready = skill > 0 && (skill != 2 || late <= 0);
        let mut go = [Side::Left, Side::Right].map(|side| ready && over(side));
        // There's no time to aim with several balls in play.
        if skill == 3 && balls.len() == 1 {
            let (x, y) = balls[0].at;
            let slow = balls[0].velocity.0.hypot(balls[0].velocity.1);
            let mut flip = go[0] || go[1];
            // Hold a ball that's slow enough until it settles. Then let it roll for a while, and flip.
            if roll > 0.0 {
                roll -= 0.01;
                flip = roll <= 0.0;
            } else if y > 13.5 && y < 16.0 && (1.6..7.6).contains(&x) && slow < 9.0 {
                flip = true;
                held = if slow < 0.3 { held + 0.01 } else { 0.0 };
                if held > 0.1 {
                    (flip, held) = (false, 0.0);
                    roll = 0.56 + rng.below(17) as f64 / 100.0;
                }
            }
            go = [flip && x < 4.6, flip && x >= 4.6];
        }
        g.flip(Side::Left, go[0]);
        g.flip(Side::Right, go[1]);
        for e in g.advance(0.01) {
            inner += if e.inside { f64::from(e.points) } else { 0.0 };
            events.push(e.what);
        }
    }
    Played { inner, within, seconds: time, points: g.tally().points.into(), run: g.tally().best_run.into(), events }
}
