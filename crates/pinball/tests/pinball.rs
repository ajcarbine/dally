use dally_pinball::game::{FLIPPER_LENGTH, FLIPPER_REST};
use dally_pinball::{Event, Game, Side, Table, HEIGHT, RADIUS, THICK, WIDTH};
use dally_rng::Rng;
use std::thread;

const MS: f64 = 0.001;
const SIDES: [Side; 2] = [Side::Left, Side::Right];

fn wait(g: &mut Game, seconds: f64) {
    for _ in 0..(seconds / MS).round() as usize {
        g.advance(MS);
    }
}

fn speed(g: &Game) -> f64 {
    let (vx, vy) = g.velocity();
    vx.hypot(vy)
}

/// A ball that has rolled down to a flipper that's held up.
fn caught(side: Side) -> Game {
    let mut g = Game::new(1);
    g.flip(side, true);
    wait(&mut g, 0.2);
    let x = if side == Side::Left { 1.2 } else { 8.0 };
    g.place((x, 13.0), (0.0, 0.0));
    wait(&mut g, 4.0);
    g
}

#[test]
fn reads_tables() {
    let t = Table::plain();
    assert_eq!((t.bumpers.len(), t.slings.len(), t.gates.len()), (3, 2, 2));
    assert_eq!(t.flippers.iter().map(|f| f.side).collect::<Vec<_>>(), SIDES);
    let needed = "flipper 2 15\nlaunch 9 15\n";
    assert!(Table::parse(needed).is_some());
    for bad in ["", "flipper 2 15", "wall 1 2 3 4", "launch 9 15"] {
        assert!(Table::parse(bad).is_none(), "{bad:?}");
    }
    for bad in ["wall 1 2", "wall 1 2 3", "bumper 1 2", "bumper 1 2 0", "arc 5 5 5 90 0", "ramp 1 2", "gate a 2 3 4", "both", "both launch 9 15"] {
        assert!(Table::parse(&format!("{needed}{bad}")).is_none(), "{bad:?}");
    }
    let t = Table::parse(&format!("middle 4\n{needed}both arc 1 5 1 90 180")).unwrap();
    // Mirrored, it covers the other quarter, over the same height.
    for (x, wall) in [(0.0, 0), (8.0, 1)] {
        let (nx, ny) = t.walls[wall].nearest((x, 5.0));
        assert!((nx - x).abs() < 1e-9 && (ny - 5.0).abs() < 1e-9);
    }
}

#[test]
fn slow_screens_play_the_same_game() {
    let mut fast = Game::new(5);
    let mut slow = fast.clone();
    fast.launch(0.7);
    slow.launch(0.7);
    for _ in 0..80 {
        slow.advance(0.05);
        for _ in 0..10 {
            fast.advance(0.005);
        }
        // Rounding can leave one of them a step ahead.
        let (a, b) = (fast.ball(), slow.ball());
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.1, "{a:?} {b:?}");
    }
}

#[test]
fn a_harder_pull_goes_further() {
    let top = |pull: f64| {
        let mut g = Game::new(3);
        assert!(g.launch(pull));
        assert!(!g.launch(pull), "it's already gone");
        let mut top = HEIGHT;
        for _ in 0..1000 {
            g.advance(MS);
            top = top.min(g.ball().1);
        }
        (top, g)
    };
    let (lowest, mut short) = top(0.0);
    assert!(lowest > top(0.1).0 && top(0.1).0 > top(0.2).0);
    // Not far enough to get out, so it comes back for another try.
    wait(&mut short, 3.0);
    assert!(short.waiting() && short.still());
    assert!(!short.launch(f64::NAN));
    // Any pull from a quarter up gets out.
    for pull in 5..=20 {
        for seed in 0..20 {
            let mut g = Game::new(seed);
            g.launch(pull as f64 / 20.0);
            let out = (0..2000).any(|_| {
                g.advance(MS);
                g.ball().0 < 8.0
            });
            assert!(out, "{pull}");
        }
    }
}

#[test]
fn gates_go_one_way() {
    // Hard at the one over the lane, from the table's side of it.
    for step in 0..20 {
        let mut g = Game::new(1);
        g.place((7.0, 1.0 + step as f64 * 0.05), (30.0, 12.0));
        for _ in 0..1500 {
            g.advance(MS);
            let (x, y) = g.ball();
            assert!(x < 9.2 || y < 1.5 || g.waiting(), "{x} {y}");
        }
    }
}

#[test]
fn a_flipper_catches_and_holds() {
    for side in SIDES {
        let mut g = caught(side);
        let at = g.ball();
        assert!(speed(&g) < 0.1 && !g.waiting(), "{at:?} {}", speed(&g));
        wait(&mut g, 10.0);
        let now = g.ball();
        assert!((at.0 - now.0).hypot(at.1 - now.1) < 0.02, "held for as long as you like");
        g.flip(side, false);
        wait(&mut g, 3.0);
        assert!(g.waiting(), "let go, it rolls off");
    }
}

#[test]
fn where_the_ball_is_on_a_flipper_aims_it() {
    for (side, way) in [(Side::Left, 1.0), (Side::Right, -1.0)] {
        let shots: Vec<f64> = (0..10)
            .map(|i| {
                let mut g = caught(side);
                g.flip(side, false);
                wait(&mut g, 0.52 + 0.024 * i as f64);
                g.flip(side, true);
                wait(&mut g, 0.075);
                let (vx, vy) = g.velocity();
                assert!(speed(&g) > 16.0, "hard enough to get up the table");
                way * vx.atan2(-vy).to_degrees()
            })
            .collect();
        assert!(shots.windows(2).all(|s| s[1] > s[0]), "later goes further across: {shots:?}");
        assert!(shots[0] < 5.0 && shots[9] > 38.0, "{shots:?}");
        // And evenly, so it can be learned.
        assert!(shots.windows(2).all(|s| s[1] - s[0] < 10.0), "{shots:?}");
    }
}

/// The ball is over or under the left flipper, and not past either end. Says which: true is under.
fn under(g: &Game) -> Option<bool> {
    let (x, y) = g.ball();
    let pivot = g.table().flippers[0].at;
    let slope = (FLIPPER_REST - g.raised(Side::Left)).to_radians();
    let across = x - pivot.0;
    (0.0..FLIPPER_LENGTH * slope.cos()).contains(&across).then(|| y > pivot.1 + across * slope.tan())
}

#[test]
fn the_fastest_ball_never_goes_through_a_flipper() {
    let mut met = 0;
    // Resting, held, and on its way up from every moment.
    for flip_at in (0..100).chain([10_000]) {
        for i in 0..20 {
            let mut g = Game::new(1);
            g.place((2.9 + i as f64 * 0.05, 13.0), (0.0, 46.0));
            for ms in 0..120 {
                if ms == flip_at {
                    g.flip(Side::Left, true);
                }
                let knocked = g.advance(MS).iter().any(|e| matches!(e, Event::Knock(_)));
                met += u32::from(knocked);
                // Until it's past the end, it can only be above.
                let Some(under) = under(&g) else { break };
                assert!(!under, "flipped at {flip_at}: {:?}", g.ball());
            }
        }
    }
    assert!(met > 1000, "{met}");
}

/// Plays at random for a while: some of it careful, some of it only mashing.
fn soak(seed: u64) {
    let mut rng = Rng::new(seed);
    let mut g = Game::new(seed);
    let mashing = seed % 2 == 1;
    let (mut anchor, mut idle, mut out) = ((0.0, 0.0), 0.0, false);
    let mut bumped = 0;
    for ms in 0..240_000 {
        if g.waiting() {
            g.launch(rng.below(1001) as f64 / 1000.0);
            out = false;
        }
        if ms % 20 == 0 {
            let (x, y) = g.ball();
            for (side, near) in [(Side::Left, 2.4..4.6), (Side::Right, 4.6..6.8)] {
                if mashing {
                    if rng.below(8) == 0 {
                        g.flip(side, rng.below(2) == 0);
                    }
                } else {
                    g.flip(side, y > 14.7 && y < 16.7 && near.contains(&x) && rng.below(5) > 0);
                }
            }
        }
        let was = g.ball();
        let events = g.advance(MS);
        bumped += events.iter().filter(|e| matches!(e, Event::Bumper(_))).count();
        if g.waiting() {
            continue;
        }
        let (x, y) = g.ball();
        assert!((x - was.0).hypot(y - was.1) < 0.3, "jumped from {was:?} to {:?}", (x, y));
        assert!((RADIUS..=WIDTH - RADIUS).contains(&x), "{x} {y}");
        assert!(y > 5.0 || (x - 5.0).hypot(y - 5.0) <= 5.0 - RADIUS, "{x} {y}");
        assert!(g.buried() < 0.08, "{} deep at {x} {y}", g.buried());
        assert!(speed(&g) < 60.0);
        out |= x < 8.0;
        assert!(!out || x < 9.2 || y < 2.5, "back in the lane at {x} {y}");

        let holding = SIDES.iter().any(|&s| g.raised(s) > 0.0);
        if (x - anchor.0).hypot(y - anchor.1) > 0.5 || holding {
            (anchor, idle) = ((x, y), 0.0);
        }
        idle += MS;
        assert!(idle < 5.0, "stuck at {x} {y}");
    }
    assert!(bumped > 0);
}

/// Several tests, so they run side by side.
fn soak_all(seeds: std::ops::Range<u64>) {
    let games: Vec<_> = seeds.map(|s| thread::spawn(move || soak(s))).collect();
    games.into_iter().for_each(|g| g.join().unwrap());
}
#[test]
fn nothing_goes_through_or_gets_stuck() {
    soak_all(0..8);
}
#[test]
fn nothing_goes_through_or_gets_stuck_in_more_games() {
    soak_all(8..16);
}

#[test]
fn a_stuck_ball_gets_free() {
    let mut g = Game::new(2);
    // Balanced on the very tip of a sling.
    let (x, y) = g.table().slings[0].0[0];
    g.place((x, y - RADIUS - THICK), (0.0, 0.0));
    wait(&mut g, 2.9);
    assert!((g.ball().0 - x).abs() < 1e-6 && speed(&g) < 0.1);
    wait(&mut g, 0.3);
    assert!(speed(&g) > 5.0);
}

#[test]
fn saves_everything_in_motion() {
    let mut g = Game::new(9);
    g.launch(0.6);
    let mut rng = Rng::new(4);
    for _ in 0..200 {
        for side in SIDES {
            g.flip(side, rng.below(2) == 0);
        }
        wait(&mut g, rng.below(200) as f64 * MS);
        if g.waiting() {
            g.launch(0.8);
        }
        let mut copy = Game::load(&g.save()).unwrap();
        assert_eq!(copy, g);
        let mut original = g.clone();
        wait(&mut copy, 1.0);
        wait(&mut original, 1.0);
        assert_eq!(copy, original, "it goes on the same way");
    }
}

#[test]
fn rejects_damaged_saves() {
    let mut g = Game::new(9);
    g.launch(0.6);
    wait(&mut g, 0.8);
    let good = g.save();
    for length in 0..good.len() {
        assert!(Game::load(&good[..length]).is_none());
    }
    assert!(Game::load(&[&good[..], &[0]].concat()).is_none());
    // Any other byte either fails or gives a game that can be played.
    let mut rng = Rng::new(1);
    for i in 0..good.len() {
        for _ in 0..20 {
            let mut bad = good.clone();
            bad[i] = rng.below(256) as u8;
            if let Some(mut g) = Game::load(&bad) {
                wait(&mut g, 0.3);
                let (x, y) = g.ball();
                assert!(x.is_finite() && y.is_finite() && speed(&g) < 100.0);
            }
        }
    }
}
