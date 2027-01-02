use dally_pinball::game::{FLIPPER_ENDS, FLIPPER_LENGTH, FLIPPER_REST};
use dally_pinball::game::{BALLS, HOT, MOST_BALLS, MOST_IN_PLAY, MOST_LEVEL, NUDGES, TIDE_OUT, VANES};
use dally_pinball::{Event, Game, Goal, InPlay, Side, Shape, Table, What, ARCADE, FAIR, FORGE, HEIGHT, KITCHEN, MINE, PIECES, PLAIN, RADIUS, REEF, THICK, WIDTH};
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
    let mut g = Game::new(PLAIN, 1);
    g.flip(side, true);
    wait(&mut g, 0.2);
    let x = if side == Side::Left { 1.2 } else { 8.0 };
    g.place((x, 13.0), (0.0, 0.0));
    wait(&mut g, 4.0);
    g
}

#[test]
fn reads_tables() {
    let t = &Table::all()[PLAIN];
    assert_eq!((t.bumpers.len(), t.slings.len(), t.gates.len()), (3, 2, 2));
    assert_eq!(t.flippers.iter().map(|f| f.side).collect::<Vec<_>>(), SIDES);
    let t = &Table::all()[FORGE];
    assert_eq!((t.bumpers.len(), t.lights.len(), t.drops.len(), t.rolls.len(), t.holes.len()), (4, 5, 6, 7, 2));
    assert_eq!((t.ramps.len(), t.spinners.len(), t.lanes.len(), t.bellows.len(), t.jobs.len()), (2, 2, 2, 2, 5));
    let t = &Table::all()[REEF];
    assert_eq!((t.bumpers.len(), t.lights.len(), t.drops.len(), t.rolls.len(), t.holes.len()), (4, 5, 6, 8, 2));
    assert_eq!((t.ramps.len(), t.spinners.len(), t.lanes.len(), t.bellows.len(), t.jobs.len()), (2, 2, 2, 2, 5));
    assert!(t.tide.is_some() && Table::all()[FORGE].tide.is_none());
    let t = &Table::all()[KITCHEN];
    assert_eq!((t.bumpers.len(), t.lights.len(), t.drops.len(), t.rolls.len(), t.holes.len()), (4, 5, 4, 7, 2));
    assert_eq!((t.ramps.len(), t.spinners.len(), t.lanes.len(), t.bellows.len(), t.jobs.len()), (2, 2, 2, 2, 5));
    assert_eq!(t.vegs.len(), 3);
    let t = &Table::all()[MINE];
    assert_eq!((t.bumpers.len(), t.lights.len(), t.drops.len(), t.rolls.len(), t.holes.len()), (4, 5, 6, 7, 2));
    assert_eq!((t.ramps.len(), t.spinners.len(), t.lanes.len(), t.bellows.len(), t.jobs.len()), (2, 1, 1, 2, 5));
    assert!(t.geode.is_some() && Table::all()[KITCHEN].geode.is_none());
    let t = &Table::all()[FAIR];
    assert_eq!((t.bumpers.len(), t.lights.len(), t.drops.len(), t.rolls.len(), t.holes.len()), (4, 5, 7, 7, 2));
    assert_eq!((t.ramps.len(), t.spinners.len(), t.lanes.len(), t.bellows.len(), t.jobs.len()), (2, 2, 2, 2, 5));
    assert_eq!(t.pinwheels.iter().map(|p| p.way).collect::<Vec<_>>(), [1.0, -1.0]);
    let needed = "flipper 2 15\nlaunch 9 15\n";
    assert!(Table::parse(needed).is_some());
    for bad in ["", "flipper 2 15", "wall 1 2 3 4", "launch 9 15"] {
        assert!(Table::parse(bad).is_none(), "{bad:?}");
    }
    for bad in ["wall 1 2", "wall 1 2 3", "bumper 1 2", "bumper 1 2 0", "arc 5 5 5 90 0", "ramp 1 2 3", "ramp 9 1 2 1 3 1 4", "ramp 1 2 3 2 3 2 3", "drop 0 1 2 3", "drop -1 1 2 3 4", "roll 0 1", "hole 1 2 3", "job", "job bumper", "job bumper 1", "job hole0 1", "job lane 1", "gate a 2 3 4", "both", "both launch 9 15", "light 1 2", "bellows 1", "job bank 1", "tide", "tide 20", "both tide 5", "veg 1 2 3", "veg 1 2 0 3", "job chop 1", "geode 1 2", "geode 1 2 0", "both geode 1 2 3", "job geode 1", "pinwheel 1 2 3", "pinwheel 1 2 0 1", "pinwheel 1 2 3 2", "job pinwheel 1"] {
        assert!(Table::parse(&format!("{needed}{bad}")).is_none(), "{bad:?}");
    }
    let t = Table::parse(&format!("middle 4\n{needed}both arc 1 5 1 90 180")).unwrap();
    // Mirrored, it covers the other quarter, over the same height.
    for (x, wall) in [(0.0, 0), (8.0, 1)] {
        let (nx, ny) = t.walls[wall].nearest((x, 5.0));
        assert!((nx - x).abs() < 1e-9 && (ny - 5.0).abs() < 1e-9);
    }
}

/// The same check on each table, side by side.
fn on_every_table(check: fn(usize)) {
    thread::scope(|all| {
        for table in 0..Table::all().len() {
            all.spawn(move || check(table));
        }
    });
}

#[test]
fn slow_screens_play_the_same_game() {
    let mut fast = Game::new(PLAIN, 5);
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
        let mut g = Game::new(PLAIN, 3);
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
            for table in 0..Table::all().len() {
                let mut g = Game::new(table, seed);
                g.launch(pull as f64 / 20.0);
                let out = (0..2000).any(|_| {
                    g.advance(MS);
                    g.ball().0 < 8.0
                });
                assert!(out, "{pull}");
            }
        }
    }
}

#[test]
fn gates_go_one_way() {
    // Hard at the one over the lane, from the table's side of it.
    for step in 0..20 {
        let mut g = Game::new(PLAIN, 1);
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
            let mut g = Game::new(PLAIN, 1);
            g.place((2.9 + i as f64 * 0.05, 13.0), (0.0, 46.0));
            for ms in 0..120 {
                if ms == flip_at {
                    g.flip(Side::Left, true);
                }
                let knocked = g.advance(MS).iter().any(|e| e.what == What::Knock);
                met += u32::from(knocked);
                // Until it's past the end, it can only be above.
                let Some(under) = under(&g) else { break };
                assert!(!under, "flipped at {flip_at}: {:?}", g.ball());
            }
        }
    }
    assert!(met > 1000, "{met}");
}

/// A ball is still in play until all of it is off the bottom, so the walls have to go on that far too.
#[test]
fn a_ball_never_goes_under_the_walls_on_its_way_out() {
    on_every_table(|table| {
        for (x, way) in [(0.5, -1.0), (8.7, 1.0)] {
            for across in 1..40 {
                for down in 1..20 {
                    let mut g = Game::new(table, 1);
                    g.place((x, 17.9), (way * across as f64, down as f64));
                    while !g.waiting() {
                        let (x, y) = g.ball();
                        // A hair for rounding.
                        let within = RADIUS + THICK - 1e-9..=9.2 - RADIUS - THICK + 1e-9;
                        assert!(within.contains(&x), "table {table}, {across} across and {down} down: {x} {y}");
                        g.advance(MS);
                    }
                }
            }
        }
    });
}

/// How much wider the ball is than the gap between the flippers' tips, when both are level. A ball that's
/// there as they go by has to be this far into one of them. It does no harm: they're level for only a few
/// milliseconds, and then the ball goes on up or down.
fn squeeze(g: &Game) -> f64 {
    let [left, right] = [0, 1].map(|i| g.table().flippers[i].at.0);
    2.0 * (FLIPPER_LENGTH + FLIPPER_ENDS.1 + RADIUS) - (right - left)
}
fn between_tips(g: &Game, (x, y): (f64, f64)) -> bool {
    let [left, right] = [0, 1].map(|i| g.table().flippers[i].at);
    (x - (left.0 + right.0) / 2.0).abs() < 0.1 && (y - left.1).abs() < 0.4
}

/// How one ball in a long game is getting on.
#[derive(Clone, Copy, Default)]
struct Watched {
    anchor: (f64, f64),
    idle: f64,
    /// Seconds on a ramp, in a hole, or on a pinwheel.
    riding: f64,
    /// It's been out of the lane that it was launched up.
    out: bool,
}

/// The ball in the little machine stays where it can, and keeps moving.
fn watch_small(g: &Game, w: &mut Watched) {
    let (x, y) = g.ball();
    assert!((RADIUS..=WIDTH - RADIUS).contains(&x), "inside: {x} {y}");
    assert!(y > 5.0 || (x - 5.0).hypot(y - 5.0) <= 5.0 - RADIUS, "inside: {x} {y}");
    let deepest = if between_tips(g, (x, y)) { squeeze(g) + 1e-9 } else { 0.08 };
    assert!(g.buried() < deepest, "inside: {} deep at {x} {y}", g.buried());
    if (x - w.anchor.0).hypot(y - w.anchor.1) > 0.5 || SIDES.iter().any(|&s| g.raised(s) > 0.0) {
        (w.anchor, w.idle) = ((x, y), 0.0);
    }
    w.idle += MS;
    assert!(w.idle < 5.0, "inside: stuck at {x} {y}");
}

/// Plays at random for a while: some of it careful, some of it only mashing. Returns what happened.
fn soak(table: usize, seed: u64) -> Vec<Event> {
    let mut rng = Rng::new(seed);
    let mut g = Game::new(table, seed);
    let mashing = seed % 2 == 1;
    let mut watched = vec![Watched::default()];
    let mut inside = Watched::default();
    let mut all = Vec::new();
    for ms in 0..240_000 {
        if g.over() {
            g = Game::new(table, seed + ms);
        }
        if g.waiting() {
            g.launch(rng.below(1001) as f64 / 1000.0);
            watched = vec![Watched::default()];
        }
        if ms % 20 == 0 {
            for (side, near) in [(Side::Left, 2.4..4.6), (Side::Right, 4.6..6.8)] {
                if mashing {
                    if rng.below(8) == 0 {
                        g.flip(side, rng.below(2) == 0);
                    }
                } else {
                    let (on, near) = match g.small().filter(|_| g.inside()) {
                        Some(small) => (small, near.start + 0.4..near.end + 0.4),
                        None => (&g, near),
                    };
                    let over = on.in_play().any(|b| b.at.1 > 14.7 && b.at.1 < 16.7 && near.contains(&b.at.0));
                    g.flip(side, over && rng.below(5) > 0);
                }
            }
            if rng.below(100) == 0 {
                g.nudge(rng.below(3) as i8 - 1);
            }
        }
        let was: Vec<InPlay> = g.in_play().collect();
        let (before, balls) = (g.tally(), g.balls());
        let events = g.advance(MS);
        let made: u32 = events.iter().map(|e| e.points).sum();
        assert_eq!(g.tally().points, before.points + made, "every point is for something");
        let count = |what| events.iter().filter(|e| e.what == what).count();
        assert_eq!(usize::from(balls) + count(What::Extra), usize::from(g.balls()) + count(What::Lost));
        assert!(g.balls() <= MOST_BALLS);
        let now: Vec<InPlay> = g.in_play().collect();
        assert_eq!(was.len() + count(What::Emerge), now.len() + count(What::Gone));
        assert!(now.len() <= MOST_IN_PLAY);
        // With one gone, there's no telling which of the rest is which.
        let same = count(What::Gone) == 0;
        if !same {
            watched.clear();
        }
        watched.resize(now.len(), Watched { out: true, ..Watched::default() });
        all.extend(events);
        if g.waiting() {
            continue;
        }
        if g.inside() || was[0].inside {
            // What's out here waits, and the little machine is watched on its own.
            watched = vec![Watched { out: true, ..Watched::default() }];
            match g.small().filter(|_| g.inside()) {
                Some(small) => watch_small(small, &mut inside),
                None => inside = Watched::default(),
            }
            continue;
        }
        let holding = SIDES.iter().any(|&s| g.raised(s) > 0.0);
        for (i, (ball, w)) in now.iter().zip(&mut watched).enumerate() {
            let (x, y) = ball.at;
            if let Some(was) = was.get(i).filter(|_| same) {
                assert!((x - was.at.0).hypot(y - was.at.1) < 0.3, "jumped from {was:?} to {:?}", (x, y));
            }
            assert!((RADIUS..=WIDTH - RADIUS).contains(&x), "{x} {y}");
            assert!(y > 5.0 || (x - 5.0).hypot(y - 5.0) <= 5.0 - RADIUS, "{x} {y}");
            let deepest = if between_tips(&g, ball.at) { squeeze(&g) + 1e-9 } else { 0.08 };
            let held = ball.ramp.is_some() || ball.sunk || ball.pinwheel.is_some();
            assert!(held || g.buried_at(ball.at) < deepest, "{} deep at {x} {y}", g.buried_at(ball.at));
            assert!(ball.velocity.0.hypot(ball.velocity.1) < 60.0);
            // Up on a ramp, it's over everything else. In a hole, it's only there for a moment.
            w.riding = if held { w.riding + MS } else { 0.0 };
            assert!(w.riding < 4.0, "held at {x} {y}");
            w.out |= x < 8.0;
            assert!(!w.out || x < 9.2 || y < 2.5, "back in the lane at {x} {y}");
            if (x - w.anchor.0).hypot(y - w.anchor.1) > 0.5 || holding {
                (w.anchor, w.idle) = (ball.at, 0.0);
            }
            w.idle += MS;
            assert!(w.idle < 5.0, "stuck at {x} {y}");
            for other in now[..i].iter().filter(|o| !held && !o.sunk && o.ramp.is_none()) {
                let gap = (x - other.at.0).hypot(y - other.at.1);
                assert!(gap > 1.5 * RADIUS, "two balls {gap} apart at {x} {y}");
            }
        }
    }
    all
}

/// Several tests, so they run side by side. Between them, everything on the table gets hit.
fn soak_all(table: usize, seeds: std::ops::Range<u64>) {
    let games: Vec<_> = seeds.map(|s| thread::spawn(move || soak(table, s))).collect();
    let all: Vec<Event> = games.into_iter().flat_map(|g| g.join().unwrap()).collect();
    let t = &Table::all()[table];
    let parts = [
        (What::Bumper, t.bumpers.len()),
        (What::Sling, t.slings.len()),
        (What::Light, t.lights.len()),
        (What::Roll, t.rolls.len()),
        (What::Set, if t.rolls.is_empty() { 0 } else { 2 }),
        (What::Caught, t.holes.len()),
        (What::Thrown, t.holes.len()),
        (What::Climb, t.ramps.len()),
        (What::Ramp, t.ramps.len()),
        (What::Step, t.jobs.len().min(1)),
        (What::Spin, t.spinners.len()),
        (What::Lane, t.lanes.len()),
        // With a tide, it takes luck to be there while it's in, so that has a test of its own.
        (What::Blown, if t.tide.is_some() { 0 } else { t.bellows.len() }),
        (What::Chop, t.vegs.len() * PIECES),
        (What::Chopped, t.vegs.len()),
        (What::Cleared, t.vegs.len().min(1)),
        (What::Splash, if t.tide.is_some() { 2 } else { 0 }),
        (What::Open, usize::from(t.geode.is_some())),
        (What::Crystal, usize::from(t.geode.is_some())),
        (What::Emerge, if t.geode.is_some() { MOST_IN_PLAY - 1 } else { 0 }),
        (What::Gone, usize::from(t.geode.is_some())),
        (What::Clack, usize::from(t.geode.is_some())),
        (What::Ride, t.pinwheels.len()),
        (What::Around, t.pinwheels.len()),
        (What::Flung, t.pinwheels.len()),
    ];
    // Everything in the little machine too, and the way out of both ends of it.
    if let Some(small) = &t.small {
        let inside = |whats: &[What], which| all.iter().any(|e| e.inside && e.which == which && whats.contains(&e.what));
        (0..small.bumpers.len()).for_each(|i| assert!(inside(&[What::Bumper], i), "inside: bumper {i}"));
        (0..small.drops.len()).for_each(|i| assert!(inside(&[What::Drop, What::Bank], i), "inside: drop {i}"));
        (0..small.rolls.len()).for_each(|i| assert!(inside(&[What::Roll, What::Set], i), "inside: roll {i}"));
        (0..small.spinners.len()).for_each(|i| assert!(inside(&[What::Spin], i), "inside: spinner {i}"));
        for what in [What::Dive, What::Surface, What::Loop] {
            assert!(has(&all, what), "{what:?}");
        }
    }
    let all: Vec<Event> = all.into_iter().filter(|e| !e.inside).collect();
    // Whichever of a bank goes down last counts for the bank instead.
    for which in 0..t.drops.len() {
        assert!(all.iter().any(|e| matches!(e.what, What::Drop | What::Bank) && e.which == which), "drop {which}");
    }
    for (what, count) in parts {
        for which in 0..count {
            assert!(all.iter().any(|e| e.what == what && e.which == which), "{what:?} {which}");
        }
    }
}
#[test]
fn nothing_goes_through_or_gets_stuck() {
    soak_all(PLAIN, 0..8);
}
#[test]
fn nothing_goes_through_or_gets_stuck_in_more_games() {
    soak_all(PLAIN, 8..16);
}
#[test]
fn nothing_goes_through_or_gets_stuck_in_the_forge() {
    // All together, since a ball only gets to the lane on the outside right in a quarter of them.
    soak_all(FORGE, 0..20);
}
#[test]
fn nothing_goes_through_or_gets_stuck_on_the_reef() {
    // All together, since a ball seldom gets to the lanes on the outside.
    soak_all(REEF, 0..24);
}

#[test]
fn nothing_goes_through_or_gets_stuck_in_the_kitchen() {
    // All together, as on the reef.
    soak_all(KITCHEN, 0..24);
}

#[test]
fn nothing_goes_through_or_gets_stuck_in_the_mine() {
    // All together, as on the reef.
    soak_all(MINE, 0..24);
}

#[test]
fn nothing_goes_through_or_gets_stuck_in_the_arcade() {
    // All together, as on the reef.
    soak_all(ARCADE, 0..24);
}

#[test]
fn nothing_goes_through_or_gets_stuck_at_the_fair() {
    // All together, as on the reef.
    soak_all(FAIR, 0..24);
}

/// Bounce the ball straight into a light until it counts.
fn hit(g: &mut Game, light: usize) -> Vec<Event> {
    let light_at = g.table().lights[light];
    // They hang down, so from below.
    g.place((light_at.at.0, light_at.at.1 + light_at.r + RADIUS + 0.05), (0.0, -8.0));
    for _ in 0..50 {
        let events = g.advance(MS);
        if events.iter().any(|e| e.what == What::Light) {
            return events;
        }
    }
    panic!("missed light {light}");
}

fn has(events: &[Event], what: What) -> bool {
    events.iter().any(|e| e.what == what)
}

#[test]
fn lighting_them_all_makes_everything_score_more_for_a_while() {
    let mut g = Game::new(FORGE, 1);
    for round in 1..=5 {
        // It takes one more hit each time, up to three.
        for turn in 1..=round.min(3) {
            assert_eq!(g.times(), 1);
            for light in 0..5 {
                let events = hit(&mut g, light);
                assert_eq!(events.iter().find(|e| e.what == What::Light).unwrap().points, 500);
                let lit = g.lights().nth(light).unwrap();
                assert_eq!(lit == 1.0, turn == round.min(3), "{lit}");
                assert_eq!(has(&events, What::Hot), light == 4 && turn == round.min(3));
            }
        }
        assert_eq!(g.times(), (round + 1).min(5));
        assert_eq!((g.tally().hot, g.heat() > 0.99), (round, true));
        assert!(g.lights().all(|l| l == 1.0));
        assert_eq!(hit(&mut g, 0)[0].points, 100 * g.times(), "it's lit already");
        // The time only passes while the ball is in play.
        for _ in 0..(HOT / MS) as usize {
            g.place((4.6, 12.0), (0.0, 0.0));
            if has(&g.advance(MS), What::Cooled) {
                break;
            }
        }
        assert_eq!((g.times(), g.lights().sum::<f64>()), (1, 0.0));
    }
}

/// Let the ball fall into the bellows on the left, and see how high it gets.
fn fall(g: &mut Game) -> (f64, bool) {
    fall_at(g, 0.4)
}
fn fall_at(g: &mut Game, x: f64) -> (f64, bool) {
    g.place((x, 13.0), (0.0, 4.0));
    let (mut top, mut blown) = (HEIGHT, false);
    for _ in 0..3000 {
        blown |= has(&g.advance(MS), What::Blown);
        if g.waiting() {
            break;
        }
        if blown {
            top = top.min(g.ball().1);
        }
    }
    (top, blown)
}

#[test]
fn full_bellows_blow_a_ball_back_up() {
    let mut g = Game::new(FORGE, 1);
    let (top, blown) = fall(&mut g);
    assert!(blown && top < 1.0 && !g.waiting(), "over the top of the table: {top}");
    assert_eq!(g.bellows().next(), Some((false, false)));
    assert!(!fall(&mut g).1 && g.balls() == BALLS - 1, "they're empty now");
    assert!(g.bellows().all(|b| b.0), "each ball starts with them full");
    fall(&mut g);
    // Knocking down a bank fills the ones on its side.
    assert!(!g.bellows().next().unwrap().0);
    for i in [0, 2, 4] {
        assert_eq!(g.bellows().next(), Some((false, false)));
        shoot_drop(&mut g, i);
    }
    assert_eq!(g.bellows().next(), Some((true, false)));
}

/// Send the ball straight into a target.
fn shoot_drop(g: &mut Game, i: usize) -> Vec<Event> {
    knock_over(g, i).into_iter().filter(|e| matches!(e.what, What::Drop | What::Bank)).collect()
}
/// And everything that comes of it.
fn knock_over(g: &mut Game, i: usize) -> Vec<Event> {
    let (a, b) = g.table().drops[i].line;
    let way = if a.0 < 4.6 { 1.0 } else { -1.0 };
    if a.1 == b.1 {
        // It faces down the table.
        g.place(((a.0 + b.0) / 2.0, a.1 + 0.4), (0.0, -8.0));
    } else {
        g.place((a.0 + 0.4 * way, (a.1 + b.1) / 2.0), (-8.0 * way, 0.0));
    }
    (0..60).flat_map(|_| g.advance(MS)).collect()
}

#[test]
fn targets_go_down_and_come_back_up() {
    let mut g = Game::new(FORGE, 1);
    let left: Vec<usize> = (0..6).filter(|&i| g.table().drops[i].bank == 0).collect();
    for (n, &i) in left.iter().enumerate() {
        let events = shoot_drop(&mut g, i);
        assert_eq!(events.iter().map(|e| (e.what, e.which)).collect::<Vec<_>>(), [(if n == 2 { What::Bank } else { What::Drop }, i)]);
        assert!(g.down()[i]);
        assert!(shoot_drop(&mut g, i).is_empty(), "it's down already");
    }
    // Not while the ball is where they'd be.
    for _ in 0..3000 {
        g.place((1.4, 11.0), (0.0, 0.0));
        g.advance(MS);
    }
    assert!(left.iter().all(|&i| g.down()[i]));
    g.place((4.6, 11.0), (0.0, 0.0));
    g.advance(MS * 2.0);
    assert!(g.down().iter().all(|d| !d));
}

/// Knock down all of a bank.
fn clear(g: &mut Game, bank: usize) -> Vec<Event> {
    let all: Vec<usize> = (0..g.table().drops.len()).filter(|&i| g.table().drops[i].bank == bank).collect();
    all.into_iter().flat_map(|i| shoot_drop(g, i)).collect()
}
/// Keep the ball still, out of the way of everything, for this long.
fn hover(g: &mut Game, seconds: f64) {
    for _ in 0..(seconds / MS).round() as usize {
        g.place((4.6, 12.0), (0.0, 0.0));
        g.advance(MS);
    }
}

#[test]
fn a_bank_brings_the_tide_in_and_it_goes_out_by_itself() {
    let mut g = Game::new(REEF, 1);
    assert!(g.water() > HEIGHT, "it starts out");
    assert!(has(&clear(&mut g, 0), What::Bank));
    hover(&mut g, 2.0);
    let first = g.water();
    assert!(first < g.table().flippers[0].at.1 - 2.0, "over the flippers: {first}");
    // The other one brings it higher, but never past where it's meant to come.
    clear(&mut g, 1);
    hover(&mut g, 2.0);
    let high = g.table().tide.unwrap();
    assert!(g.water() < first - 2.0 && g.water() >= high);
    for bank in [0, 1] {
        clear(&mut g, bank);
        hover(&mut g, 2.0);
    }
    assert!(g.water() >= high && g.water() < high + 1.5);
    // It goes out steadily, so the top of it says how long is left.
    let mut last = g.water();
    for _ in 0..TIDE_OUT as usize {
        hover(&mut g, 1.0);
        assert!(g.water() >= last && g.water() - last < 0.5);
        last = g.water();
    }
    assert!(g.water() > HEIGHT);
    // No other table has one.
    let mut g = Game::new(FORGE, 1);
    clear(&mut g, 0);
    hover(&mut g, 2.0);
    assert!(g.water() > HEIGHT);
}

#[test]
fn a_ball_is_slower_under_water_and_can_still_get_up_the_table() {
    let fall = |wet: bool| {
        let mut g = Game::new(REEF, 1);
        if wet {
            clear(&mut g, 0);
            clear(&mut g, 1);
            hover(&mut g, 2.0);
        }
        g.place((4.6, 10.0), (0.0, 8.0));
        let mut ms = 0;
        while g.ball().1 < 15.0 {
            g.advance(MS);
            ms += 1;
        }
        (ms, speed(&g))
    };
    let (dry, wet) = (fall(false), fall(true));
    assert!(wet.0 as f64 > dry.0 as f64 * 1.25 && wet.1 < dry.1 * 0.7, "{dry:?} {wet:?}");

    let mut g = Game::new(REEF, 1);
    clear(&mut g, 0);
    hover(&mut g, 2.0);
    let water = g.water();
    // Up the lane on the left, about as fast as a flipper sends it.
    g.place((0.55, 14.0), (0.0, -24.0));
    let mut splashes = Vec::new();
    let mut top = HEIGHT;
    for _ in 0..1200 {
        splashes.extend(g.advance(MS).into_iter().filter(|e| e.what == What::Splash));
        top = top.min(g.ball().1);
    }
    assert!(top < 5.0, "{top} from under {water}");
    assert_eq!((splashes[0].which, splashes[0].points), (1, 0), "it came out");
    // A ball that's launched never gets wet.
    let mut g = Game::new(REEF, 1);
    clear(&mut g, 0);
    hover(&mut g, 2.0);
    g.place((9.6, 15.5), (0.0, -30.0));
    assert!((0..300).all(|_| !has(&g.advance(MS), What::Splash)));
}

#[test]
fn the_tide_lifts_a_ball_back_up_the_outside_lanes() {
    let mut g = Game::new(REEF, 1);
    assert!(g.bellows().all(|b| !b.0));
    assert!(!fall(&mut g).1, "there's no water there");
    for bank in [0, 1] {
        clear(&mut g, bank);
        hover(&mut g, 2.0);
    }
    assert!(g.bellows().all(|b| b.0));
    // For as long as it's there.
    for x in [0.4, 8.8, 0.4, 8.8] {
        let (top, blown) = fall_at(&mut g, x);
        assert!(blown && top < 9.4, "back past the targets: {top}");
    }
}

/// Roll the ball gently onto the first piece that's left of a vegetable, from above.
fn chop(g: &mut Game, veg: usize) -> Vec<Event> {
    hover(g, 0.15);
    let on = g.pieces().nth(veg).unwrap();
    let v = g.table().vegs[veg];
    let (x, y) = v.middle((0..PIECES).find(|&i| on >> i & 1 == 1).expect("there's some left"));
    let (sin, cos) = v.turn.to_radians().sin_cos();
    let away = v.r + RADIUS + 0.01;
    g.place((x + sin * away, y - cos * away), (-sin * 2.0, cos * 2.0));
    (0..30).flat_map(|_| g.advance(MS)).collect()
}

#[test]
fn a_vegetable_is_chopped_in_two_and_in_two_again() {
    let mut g = Game::new(KITCHEN, 1);
    let bits = |g: &Game| g.pieces().next().unwrap();
    assert_eq!(bits(&g), 1);
    for (n, left) in [0b110, 0b11100, 0b1111000, 0b1110000, 0b1100000, 0b1000000, 0].into_iter().enumerate() {
        let events = chop(&mut g, 0);
        assert_eq!(events.iter().filter(|e| e.what == What::Chop).map(|e| e.which).collect::<Vec<_>>(), [n]);
        assert_eq!(has(&events, What::Chopped), left == 0);
        assert_eq!(bits(&g), left);
        assert!(g.velocity().0.hypot(g.velocity().1) > 2.0, "it hops off");
    }
    // The others are still whole, so there's nothing fresh yet.
    hover(&mut g, 5.0);
    assert_eq!(g.pieces().collect::<Vec<_>>(), [0, 1, 1]);
}

#[test]
fn the_pieces_of_a_vegetable_lie_where_it_was() {
    for v in &Table::all()[KITCHEN].vegs {
        let ends = |i: usize| {
            let Shape::Line(a, b) = v.line(i) else { panic!() };
            let (sin, cos) = v.turn.to_radians().sin_cos();
            [a, b].map(|p| (p.0 - v.at.0) * cos + (p.1 - v.at.1) * sin)
        };
        let [from, to] = ends(0);
        for row in [[1, 2].as_slice(), &[3, 4, 5, 6]] {
            let all: Vec<[f64; 2]> = row.iter().map(|&i| ends(i)).collect();
            assert!((all[0][0] - from).abs() < 1e-5 && (all[all.len() - 1][1] - to).abs() < 1e-5);
            // So one that's just been chopped never has a ball in it, and there's no room for one between them.
            for two in all.windows(2) {
                let gap = two[1][0] - two[0][1] - 2.0 * v.r;
                assert!(gap > 0.05 && gap < RADIUS, "{gap}");
            }
        }
    }
}

#[test]
fn chopping_turns_up_the_steam() {
    let mut g = Game::new(KITCHEN, 1);
    let full = |g: &Game| g.bellows().map(|b| b.0).collect::<Vec<_>>();
    let empty = |g: &mut Game| {
        for x in [0.4, 8.8] {
            fall_at(g, x);
        }
        assert_eq!(full(g), [false, false]);
    };
    let all_of = |g: &mut Game, veg: usize| (0..PIECES).flat_map(|_| chop(g, veg)).collect::<Vec<_>>();
    empty(&mut g);
    // The spice rack is for the left, and a vegetable is for the right.
    clear(&mut g, 0);
    assert_eq!(full(&g), [true, false]);
    all_of(&mut g, 0);
    assert_eq!(full(&g), [true, true]);
    empty(&mut g);
    all_of(&mut g, 1);
    assert_eq!(full(&g), [false, true]);
    // All three are for both, and then there are more.
    let events = all_of(&mut g, 2);
    assert!(has(&events, What::Cleared));
    assert_eq!(full(&g), [true, true]);
    assert!(g.pieces().all(|on| on == 0));
    for _ in 0..5000 {
        g.place((4.6, 9.9), (0.0, 0.0));
        g.advance(MS);
    }
    assert!(g.pieces().all(|on| on == 0), "not under the ball");
    hover(&mut g, 0.1);
    assert!(g.pieces().all(|on| on == 1));
}

/// One hit on the geode from below.
fn crack(g: &mut Game) -> Vec<Event> {
    hover(g, 0.15);
    let geode = g.table().geode.unwrap();
    g.place((geode.at.0, geode.at.1 + geode.r + RADIUS + 0.01), (0.0, -6.0));
    (0..20).flat_map(|_| g.advance(MS)).collect()
}
/// As many as it takes. Then the balls that came out are lost, so there's only the one again.
fn open(g: &mut Game) -> Vec<Event> {
    let mut all = Vec::new();
    while !has(&all, What::Open) {
        all.extend(crack(g));
    }
    only_one(g);
    all
}
/// Keep one ball up until the others are lost.
fn only_one(g: &mut Game) {
    hover(g, 1.0);
    for _ in 0..60_000 {
        g.place((4.6, 11.0), (0.0, 0.0));
        g.advance(MS);
        if g.in_play().count() == 1 {
            return hover(g, 0.01);
        }
    }
    panic!("they never went");
}

#[test]
fn a_geode_cracks_open_and_lets_out_two_balls() {
    let mut g = Game::new(MINE, 1);
    for (round, needed) in [5, 8, 11, 14, 14].into_iter().enumerate() {
        for n in 1..=needed {
            let share = (n - 1) as f64 / needed as f64;
            assert_eq!((g.cracked(), g.in_play().count()), (share, 1));
            let events = crack(&mut g);
            assert_eq!(events.iter().filter(|e| e.what == What::Crack).map(|e| e.which).collect::<Vec<_>>(), [n]);
            assert_eq!(has(&events, What::Open), n == needed);
        }
        assert_eq!((g.cracked(), usize::from(g.opened()), g.grace()), (1.0, round + 1, true));
        // They come out one at a time, and clear of everything.
        hover(&mut g, 0.45);
        assert_eq!(g.in_play().count(), 2);
        hover(&mut g, 0.45);
        assert_eq!(g.in_play().count(), MOST_IN_PLAY);
        // It stays open while there's more than one.
        let events = crack(&mut g);
        assert!(has(&events, What::Crystal) && !has(&events, What::Crack));
        only_one(&mut g);
        assert_eq!(g.cracked(), 0.0, "a fresh one");
    }
}

#[test]
fn balls_coming_out_of_a_geode_push_others_aside() {
    for degrees in (0..360).step_by(5) {
        let mut g = Game::new(MINE, 1);
        while g.cracked() < 1.0 {
            crack(&mut g);
        }
        // Against the side of it, where a ball may be about to come out.
        let geode = g.table().geode.unwrap();
        let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
        let away = geode.r + RADIUS + 0.01;
        g.place((geode.at.0 + away * cos, geode.at.1 + away * sin), (0.0, 0.0));
        for _ in 0..1000 {
            g.advance(MS);
            let free: Vec<(f64, f64)> = g.in_play().filter(|b| b.ramp.is_none() && !b.sunk).map(|b| b.at).collect();
            for (i, a) in free.iter().enumerate() {
                for b in &free[..i] {
                    let gap = (a.0 - b.0).hypot(a.1 - b.1);
                    assert!(gap > 1.5 * RADIUS, "{gap} apart from {degrees} degrees");
                }
            }
        }
    }
}

/// In this game, a ball comes off the track for carts right onto another.
#[test]
fn a_ball_coming_off_a_ramp_pushes_others_aside() {
    soak(MINE, 100);
}

#[test]
fn losing_one_of_several_balls_costs_nothing() {
    let mut g = Game::new(MINE, 1);
    while g.in_play().count() < MOST_IN_PLAY {
        if g.cracked() < 1.0 {
            crack(&mut g);
        } else {
            hover(&mut g, 0.1);
        }
    }
    let mut left = MOST_IN_PLAY;
    while !g.waiting() {
        g.place((4.6, 16.8), (0.0, 5.0));
        let mut events = Vec::new();
        while !events.iter().any(|e: &Event| matches!(e.what, What::Gone | What::Lost | What::Returned)) {
            events.extend(g.advance(MS));
        }
        left -= events.iter().filter(|e| e.what == What::Gone).count();
        assert_eq!(g.balls(), BALLS);
        assert!(left >= 1);
        if g.waiting() {
            // It was all over soon after the geode opened, so the last one comes back.
            assert!(left == 1 && has(&events, What::Returned));
        }
    }
    // The next one starts with a whole geode.
    g.launch(1.0);
    g.advance(MS);
    assert_eq!((g.cracked(), g.in_play().count()), (0.0, 1));
}

#[test]
fn balls_bounce_off_each_other() {
    let mut g = Game::new(MINE, 1);
    while g.in_play().count() < 2 {
        if g.cracked() < 1.0 {
            crack(&mut g);
        } else {
            hover(&mut g, 0.01);
        }
    }
    // Wait for the other one to be out on the table, and drop this one on it.
    let other = |g: &Game| g.in_play().nth(1).unwrap();
    while other(&g).sunk {
        hover(&mut g, 0.01);
    }
    let at = other(&g).at;
    let (vx, vy) = other(&g).velocity;
    g.place((at.0, at.1 - 2.0 * RADIUS - 0.01), (vx, vy + 10.0));
    let events: Vec<Event> = (0..5).flat_map(|_| g.advance(MS)).collect();
    let clack = events.iter().find(|e| e.what == What::Clack).expect("they met");
    assert!(clack.hard > 8.0 && clack.points == 0);
    // Nearly all of the speed goes from one to the other.
    assert!(other(&g).velocity.1 - vy > 8.0 && g.velocity().1 - vy < 2.0);
}

/// Straight into a ramp's mouth, and what happens until it's back on the table.
fn ride(g: &mut Game, ramp: usize, speed: f64) -> Vec<Event> {
    let (mouth, way) = g.table().ramps[ramp].at(0.0);
    g.place((mouth.0 - way.0 * 0.1, mouth.1 - way.1 * 0.1), (way.0 * speed, way.1 * speed));
    let mut all = Vec::new();
    for _ in 0..5000 {
        let was = g.on_ramp();
        all.extend(g.advance(MS));
        if was.is_some() && g.on_ramp().is_none() {
            return all;
        }
    }
    panic!("still on it");
}

#[test]
fn a_ramp_takes_a_fast_ball_and_rolls_a_slow_one_back() {
    for (table, ramp) in [(FORGE, 0), (FORGE, 1), (REEF, 0), (REEF, 1), (KITCHEN, 0), (KITCHEN, 1), (MINE, 0), (MINE, 1), (FAIR, 0), (FAIR, 1)] {
        let mut g = Game::new(table, 1);
        let events = ride(&mut g, ramp, 8.0);
        assert!(has(&events, What::Climb) && !has(&events, What::Ramp));
        assert!(g.ball().1 > 8.0 && g.velocity().1 > 0.0, "back out of its mouth");
        // Each one soon after the last is worth more.
        for n in [1, 2, 3, 4, 5, 5] {
            let events = ride(&mut g, ramp, 16.0);
            assert_eq!(events.iter().find(|e| e.what == What::Ramp).unwrap().points, 1000 * n);
            let end = *g.table().ramps[ramp].path.last().unwrap();
            assert!((g.ball().0 - end.0).hypot(g.ball().1 - end.1) < 0.1);
            assert!(g.buried() < 0.01, "it's let down where there's room");
        }
    }
}

/// Onto a pinwheel that isn't turning, from below.
fn board(g: &mut Game, wheel: usize) -> Vec<Event> {
    let p = g.table().pinwheels[wheel];
    while !g.catches(wheel) {
        hover(g, 0.5);
    }
    g.place((p.at.0, p.at.1 + p.r + 0.01), (0.0, -12.0));
    let events: Vec<Event> = (0..5).flat_map(|_| g.advance(MS)).collect();
    assert!(events.iter().any(|e| (e.what, e.which) == (What::Ride, wheel)), "{events:?}");
    events
}
fn riding(g: &Game) -> Option<usize> {
    g.in_play().next().unwrap().pinwheel
}
/// How far the ball is from the middle of a pinwheel, and which way from there, in degrees clockwise.
fn place_on(g: &Game, wheel: usize) -> (f64, f64) {
    let (at, (x, y)) = (g.table().pinwheels[wheel].at, g.ball());
    ((x - at.0).hypot(y - at.1), (y - at.1).atan2(x - at.0).to_degrees())
}

#[test]
fn a_pinwheel_carries_the_ball_around_once_and_soon_lets_go() {
    for wheel in [0, 1] {
        let mut g = Game::new(FAIR, 1);
        board(&mut g, wheel);
        let p = g.table().pinwheels[wheel];
        let (mut around, mut held) = (Vec::new(), 0);
        for ms in 0..6000 {
            held = ms;
            let (_, before) = place_on(&g, wheel);
            let events = g.advance(MS);
            if riding(&g).is_none() {
                assert!(has(&events, What::Flung));
                break;
            }
            let (out, now) = place_on(&g, wheel);
            assert!(out < p.r + 1e-9);
            if ms > 400 {
                assert!((now - before).rem_euclid(360.0) < 180.0 || p.way < 0.0, "it goes its own way around");
                // Halfway between two vanes, since it goes around with them.
                let vane = g.pinwheels().nth(wheel).unwrap();
                let between = ((now - vane) / (360.0 / VANES as f64)).rem_euclid(1.0);
                assert!((between - 0.5).abs() < 0.05, "{between}");
            }
            around.extend(events.iter().filter(|e| e.what == What::Around).map(|e| e.points));
        }
        assert_eq!(around, [500]);
        // Any longer is annoying.
        assert!((500..1000).contains(&held), "{held} ms");
        // By itself, it lets go on the way up.
        let (vx, vy) = g.velocity();
        assert!(vy < -15.0 && vx.abs() < 0.4 * -vy, "{vx} {vy}");
    }
}

#[test]
fn a_flipper_makes_a_pinwheel_let_go() {
    // When it's pressed decides which way the ball goes.
    let mut ways = Vec::new();
    for wait_for in [100, 250, 400, 550] {
        for side in SIDES {
            let mut g = Game::new(FAIR, 1);
            board(&mut g, 0);
            wait(&mut g, f64::from(wait_for) * MS);
            g.nudge(0);
            assert_eq!(riding(&g), Some(0), "it can't be nudged off");
            assert_eq!(Game::load(&g.save()).as_ref(), Some(&g));
            let (out, from) = place_on(&g, 0);
            g.flip(side, true);
            assert_eq!(Game::load(&g.save()).as_ref(), Some(&g));
            let events = g.advance(MS);
            assert!(has(&events, What::Flung) && riding(&g).is_none());
            let (vx, vy) = g.velocity();
            // At a right angle to the line from the middle, clockwise.
            let way = vy.atan2(vx).to_degrees();
            assert!(((way - from - 90.0).rem_euclid(360.0) + 1.0).rem_euclid(360.0) < 2.0, "{way} from {from}");
            assert!(out < 0.95 && speed(&g) > 14.0);
            ways.push(way);
            // It's still turning, so balls roll over it for a while, and then it catches them again.
            assert!(!g.catches(0));
            let p = g.table().pinwheels[0];
            g.place((p.at.0, p.at.1 + p.r + 0.01), (0.0, -12.0));
            wait(&mut g, 0.05);
            assert_eq!(riding(&g), None);
            board(&mut g, 0);
        }
    }
    ways.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    assert_eq!(ways.len(), 4, "{ways:?}");
    // One that's already held doesn't count, so the ball isn't thrown straight off.
    let mut g = Game::new(FAIR, 1);
    g.flip(Side::Left, true);
    board(&mut g, 1);
    wait(&mut g, 0.3);
    assert_eq!(riding(&g), Some(1));
    g.flip(Side::Left, false);
    g.advance(MS);
    assert_eq!(riding(&g), Some(1));
}

/// Into a hole, and out again.
fn drop_in(g: &mut Game, hole: usize) -> Vec<Event> {
    let at = g.table().holes[hole].at;
    g.place((at.0, at.1 + 0.3), (0.0, -3.0));
    let mut all = Vec::new();
    for _ in 0..1500 {
        all.extend(g.advance(MS));
        assert!(g.in_hole().is_none() || !g.nudge(0), "it can't be nudged there");
        if has(&all, What::Thrown) {
            return all;
        }
    }
    panic!("it never came out");
}

#[test]
fn holes_hold_the_ball_and_throw_it_out() {
    for (table, hole) in [(FORGE, 0), (FORGE, 1), (REEF, 0), (REEF, 1), (KITCHEN, 0), (KITCHEN, 1), (MINE, 0), (MINE, 1), (FAIR, 0), (FAIR, 1)] {
        let mut g = Game::new(table, 1);
        let events = drop_in(&mut g, hole);
        assert_eq!(events.iter().filter(|e| e.what == What::Caught).count(), 1);
        let from = g.ball();
        wait(&mut g, 0.3);
        assert!(g.in_hole().is_none() && (g.ball().0 - from.0).hypot(g.ball().1 - from.1) > 0.5, "it doesn't fall back in");
    }
}

#[test]
fn flippers_move_the_lights_in_lanes() {
    let mut g = Game::new(FORGE, 1);
    let roll = |g: &mut Game, i: usize| {
        let (x, y) = g.table().rolls[i].at;
        g.place((x, y - 0.4), (0.0, 5.0));
        (0..60).flat_map(|_| g.advance(MS)).filter(|e| matches!(e.what, What::Roll | What::Set)).collect::<Vec<_>>()
    };
    for level in 1..=MOST_LEVEL + 1 {
        roll(&mut g, 0);
        assert_eq!(g.rolled()[..3], [true, false, false]);
        g.flip(Side::Right, true);
        assert_eq!(g.rolled()[..3], [false, true, false]);
        g.flip(Side::Left, true);
        g.flip(Side::Left, false);
        g.flip(Side::Left, true);
        assert_eq!(g.rolled()[..3], [false, false, true], "around the end");
        g.flip(Side::Left, false);
        g.flip(Side::Right, false);
        roll(&mut g, 0);
        assert_eq!(roll(&mut g, 1)[0].what, What::Set);
        assert_eq!((g.level(), g.rolled()[..3].contains(&true)), (level.min(MOST_LEVEL), false));
    }
    // All of the ones at the bottom bring back the time in which a lost ball comes back.
    assert!(!g.grace());
    for i in 3..7 {
        assert!(!g.grace());
        roll(&mut g, i);
    }
    assert!(g.grace());
}

/// Knock down the cards in front of the little machine, and shoot the ball in.
fn dive(g: &mut Game) -> Vec<Event> {
    let m = g.table().machine.unwrap();
    hover(g, 0.1);
    clear(g, m.bank);
    g.place((m.door, m.bottom() + 0.1), (1.0, -12.0));
    (0..20).flat_map(|_| g.advance(MS)).collect()
}

#[test]
fn the_little_machine_opens_and_leads_back_out() {
    let mut g = Game::new(ARCADE, 1);
    let m = g.table().machine.unwrap();
    // It's shut until the cards are down.
    g.place((m.door, m.bottom() + 0.5), (0.0, -12.0));
    assert!(!(0..50).any(|_| has(&g.advance(MS), What::Dive)));
    assert!(has(&dive(&mut g), What::Dive) && g.inside());
    let (balls, points) = (g.balls(), g.tally().points);
    // Lost in there, it drops back out, and costs nothing.
    let out = (0..120_000).any(|_| has(&g.advance(MS), What::Surface));
    assert!(out && !g.inside() && g.grace() && !g.waiting());
    assert_eq!(g.balls(), balls);
    assert!(g.tally().points > points);
    // The cards are back once the ball is out of the way.
    hover(&mut g, 0.1);
    assert!(g.down().iter().all(|&down| !down));
}

#[test]
fn the_machine_in_the_little_machine_leads_to_the_table() {
    let mut g = Game::new(ARCADE, 1);
    dive(&mut g);
    let small = g.small().unwrap().table();
    let m = small.machine.unwrap();
    let shoot = |g: &mut Game| {
        g.place_inside((m.door, m.bottom() + 1.5), (0.0, -16.0));
        (0..100).any(|_| has(&g.advance(MS), What::Loop))
    };
    // Every card has to be down, and the ones in front are only the first three.
    for (i, card) in small.drops.iter().enumerate() {
        assert!(!g.small().unwrap().open() && !shoot(&mut g), "open with {i} down");
        let (a, b) = card.line;
        let (x, y) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let way = if a.1 == b.1 { (0.0, 1.0) } else { ((5.0 - x).signum(), 0.0) };
        g.place_inside((x + way.0 * 0.5, y + way.1 * 0.5), (way.0 * -9.0, way.1 * -9.0));
        for _ in 0..40 {
            g.advance(MS);
        }
        assert!(g.small().unwrap().down()[i]);
    }
    let points = g.tally().points;
    assert!(g.small().unwrap().open() && shoot(&mut g));
    assert!(!g.inside() && !g.waiting() && g.tally().points >= points + 25_000);
}

#[test]
fn jobs_go_step_by_step() {
    for table in [FORGE, REEF, KITCHEN, MINE, FAIR, ARCADE] {
        does_every_job(Game::new(table, 1));
    }
}
fn does_every_job(mut g: Game) {
    let jobs = &g.table().jobs;
    for n in 0..jobs.len() * 2 {
        let job = &jobs[n % jobs.len()];
        for (step, &(goal, times)) in job.iter().enumerate() {
            // The second time around, there's twice the hammering.
            let times = if goal == Goal::Bumper && n >= jobs.len() { times * 2 } else { times };
            for left in (1..=times).rev() {
                let task = g.task().unwrap();
                assert_eq!((task.job, task.step, task.goal, task.times, task.left), (n % jobs.len(), step, goal, times, left));
                assert_eq!(Game::load(&g.save()).as_ref(), Some(&g));
                let balls = g.balls();
                let events = match goal {
                    Goal::Hole(hole) => drop_in(&mut g, hole),
                    Goal::Ramp => ride(&mut g, 1, 16.0),
                    Goal::Bank => {
                        hover(&mut g, 2.0);
                        let all: Vec<usize> = (0..g.table().drops.len()).filter(|&i| g.table().drops[i].bank == 0).collect();
                        all.into_iter().flat_map(|i| knock_over(&mut g, i)).collect()
                    }
                    Goal::Chop => {
                        let veg = g.pieces().position(|on| on != 0);
                        if veg.is_none() {
                            hover(&mut g, 4.1);
                        }
                        chop(&mut g, veg.unwrap_or(0))
                    }
                    Goal::Geode => open(&mut g),
                    Goal::Pinwheel => board(&mut g, 0),
                    Goal::Dive => dive(&mut g),
                    Goal::Bumper => {
                        let b = g.table().bumpers[0];
                        g.place((b.at.0, b.at.1 - b.r - RADIUS + 0.01), (0.0, 1.0));
                        g.advance(MS)
                    }
                };
                let last = left == 1;
                assert_eq!(has(&events, What::Step), last && step + 1 < job.len());
                assert_eq!(has(&events, What::Job), last && step + 1 == job.len());
                assert_eq!(g.balls() > balls, has(&events, What::Extra));
            }
        }
        assert_eq!(g.tally().jobs as usize, n + 1);
    }
    assert_eq!(g.balls(), MOST_BALLS);
}

#[test]
fn a_game_ends_with_the_last_ball() {
    for table in 0..Table::all().len() {
        let mut g = Game::new(table, 1);
        let drain = |g: &mut Game| {
            g.place((4.6, 16.8), (0.0, 5.0));
            (0..1000).flat_map(|_| if g.waiting() { Vec::new() } else { g.advance(MS) }).collect::<Vec<_>>()
        };
        // Too soon after a launch, it comes back.
        g.launch(1.0);
        assert!(g.grace() && has(&drain(&mut g), What::Returned));
        assert_eq!(g.balls(), BALLS);
        // But only once.
        assert!(g.launch(1.0) && !g.grace());
        for left in (0..BALLS).rev() {
            assert!(!g.over());
            assert!(has(&drain(&mut g), What::Lost));
            assert_eq!(g.balls(), left);
            assert_eq!(g.launch(1.0), left > 0);
            assert_eq!(g.grace(), left > 0);
            while g.grace() {
                g.place((4.6, 12.0), (0.0, 0.0));
                g.advance(MS);
            }
        }
        assert!(g.over() && g.waiting() && !g.launch(1.0) && !g.nudge(0));
        assert_eq!(Game::load(&g.save()), Some(g));
    }
}

#[test]
fn nudges_run_out_and_come_back() {
    let mut g = Game::new(FORGE, 1);
    assert!(!g.nudge(0), "there's nothing to nudge yet");
    g.place((4.6, 12.0), (0.0, 0.0));
    for way in [-1, 1] {
        let before = g.velocity().0;
        assert!(g.nudge(way));
        assert!((g.velocity().0 - before) * f64::from(way) > 1.0);
    }
    assert!(!g.nudge(0));
    for _ in 0..8010 {
        g.place((4.6, 12.0), (0.0, 0.0));
        g.advance(MS);
    }
    assert!(g.nudges() > 1.0 && g.nudges() < NUDGES);
    assert!(g.nudge(0) && g.velocity().1 < -4.0);
}

#[test]
fn a_stuck_ball_gets_free() {
    let mut g = Game::new(PLAIN, 2);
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
    on_every_table(|table| saves_all_of(Game::new(table, 9)));
}
fn saves_all_of(mut g: Game) {
    g.launch(0.6);
    let mut rng = Rng::new(4);
    let (mut held, mut most, mut rode) = ([false; 2], 1, false);
    for _ in 0..200 {
        for side in SIDES {
            g.flip(side, rng.below(2) == 0);
        }
        wait(&mut g, rng.below(200) as f64 * MS);
        if g.over() {
            g = Game::new(g.table_number(), 10);
        }
        if g.waiting() {
            g.launch(0.8);
        }
        // With the tide in, too.
        if g.table().tide.is_some() && rng.below(10) == 0 {
            clear(&mut g, 0);
        }
        // With the geode open, too.
        if g.table().geode.is_some() && g.in_play().count() == 1 && rng.below(3) == 0 {
            while g.cracked() < 1.0 {
                crack(&mut g);
            }
            wait(&mut g, (300 + rng.below(900)) as f64 * MS);
            most = most.max(g.in_play().count());
        }
        // On ramps and in holes too.
        if !g.table().ramps.is_empty() && rng.below(4) == 0 {
            let (at, way) = g.table().ramps[usize::from(rng.below(2) == 1)].at(0.0);
            g.place((at.0 - way.0 * 0.05, at.1 - way.1 * 0.05), (way.0 * 16.0, way.1 * 16.0));
            wait(&mut g, rng.below(1500) as f64 * MS);
        } else if !g.table().holes.is_empty() && rng.below(4) == 0 {
            let at = g.table().holes[usize::from(rng.below(2) == 1)].at;
            g.place((at.0, at.1 + 0.3), (0.0, -3.0));
            wait(&mut g, rng.below(1000) as f64 * MS);
        }
        // And on pinwheels.
        if !g.table().pinwheels.is_empty() && rng.below(3) == 0 {
            let wheel = usize::from(rng.below(2) == 1);
            if g.catches(wheel) {
                board(&mut g, wheel);
                wait(&mut g, rng.below(2500) as f64 * MS);
                rode |= riding(&g).is_some();
            }
        }
        held[0] |= g.on_ramp().is_some();
        held[1] |= g.in_hole().is_some();
        let mut copy = Game::load(&g.save()).unwrap();
        assert_eq!(copy, g);
        let mut original = g.clone();
        wait(&mut copy, 1.0);
        wait(&mut original, 1.0);
        assert_eq!(copy, original, "it goes on the same way");
    }
    assert!(g.table().ramps.is_empty() || held == [true; 2]);
    assert!(g.table().geode.is_none() || most == MOST_IN_PLAY);
    assert!(rode != g.table().pinwheels.is_empty());
}

#[test]
fn reads_saves_from_before_there_were_points() {
    // Made by version 1, with the ball in the air and the left flipper on its way up.
    let old = include_bytes!("v1.save");
    let g = Game::load(old).unwrap();
    assert_eq!((g.table_number(), g.balls(), g.tally().points), (PLAIN, BALLS, 0));
    assert!(!g.waiting() && g.raised(Side::Left) > 0.0);
    let at = (1.958784089409412, 1.4494973285535069);
    assert!((g.ball().0 - at.0).hypot(g.ball().1 - at.1) < 1e-9);
    assert!(Game::load(&old[..old.len() - 1]).is_none());
}

#[test]
fn rejects_damaged_saves() {
    on_every_table(|table| {
        let mut g = Game::new(table, 9);
        g.launch(0.6);
        wait(&mut g, 0.8);
        damages(&g);
    });
    // With every ball out, and one still on its way.
    let mut g = Game::new(MINE, 9);
    while g.in_play().count() < MOST_IN_PLAY {
        if g.cracked() < 1.0 {
            crack(&mut g);
        } else {
            hover(&mut g, 0.01);
        }
    }
    damages(&g);
    let mut g = Game::new(FAIR, 9);
    board(&mut g, 0);
    wait(&mut g, 0.7);
    damages(&g);
}
fn damages(g: &Game) {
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
