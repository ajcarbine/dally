//! Plays many games with simulated players, and checks every frame.

use dally_corral::{CELLS, Cell, Event, Game, HEIGHT, LEVELS, MOST_BALLS, RADIUS, WIDTH};
use dally_rng::Rng;

const FRAME: f64 = 1.0 / 60.0;

fn chance(rng: &mut Rng) -> f64 {
    rng.below(1 << 20) as f64 / (1 << 20) as f64
}

/// The open cells that can be reached from any of these.
fn reach(cells: &[Cell; CELLS], from: &[usize]) -> Vec<bool> {
    let mut seen = vec![false; CELLS];
    let mut next = from.to_vec();
    while let Some(c) = next.pop() {
        if cells[c] != Cell::Open || std::mem::replace(&mut seen[c], true) {
            continue;
        }
        let (col, row) = (c % WIDTH, c / WIDTH);
        next.extend((col > 0).then(|| c - 1));
        next.extend((col + 1 < WIDTH).then_some(c + 1));
        next.extend((row > 0).then(|| c - WIDTH));
        next.extend((row + 1 < HEIGHT).then_some(c + WIDTH));
    }
    seen
}

fn cell_at((x, y): (f64, f64)) -> usize {
    assert!((0.0..WIDTH as f64).contains(&x) && (0.0..HEIGHT as f64).contains(&y), "a ball left the field at {x}, {y}");
    y as usize * WIDTH + x as usize
}

/// How far a ball is into anything solid.
fn overlap(cells: &[Cell; CELLS], (x, y): (f64, f64)) -> f64 {
    let mut worst = (RADIUS - x).max(x + RADIUS - WIDTH as f64).max(RADIUS - y).max(y + RADIUS - HEIGHT as f64);
    for c in (0..CELLS).filter(|&c| cells[c] != Cell::Open) {
        let (left, top) = ((c % WIDTH) as f64, (c / WIDTH) as f64);
        let across = (x + RADIUS - left).min(left + 1.0 - x + RADIUS);
        let down = (y + RADIUS - top).min(top + 1.0 - y + RADIUS);
        worst = worst.max(across.min(down));
    }
    worst
}

/// Let time pass, and check that everything about it was fair.
fn advance(g: &mut Game, seconds: f64) -> Vec<Event> {
    let before = g.clone();
    let events = g.advance(seconds);
    let (then, now) = (before.cells(), g.cells());
    let balls: Vec<(f64, f64)> = g.balls().collect();

    for (was, &is) in before.balls().zip(&balls) {
        // Up to one step is drawn ahead of where the ball has got to.
        assert!(overlap(now, is) < 0.06, "a ball is in a wall at {is:?}");
        let (from, to) = (cell_at(was), cell_at(is));
        assert!(from == to || reach(then, &[from])[to], "a ball got through a wall from {was:?} to {is:?}");
    }
    let held = reach(now, &balls.iter().map(|&b| cell_at(b)).collect::<Vec<_>>());
    for c in 0..CELLS {
        let merged = then[c] == Cell::Wall && now[c] == Cell::Filled;
        assert!(then[c] == Cell::Open || then[c] == now[c] || merged, "something solid changed");
        assert_eq!(now[c] == Cell::Open, held[c], "cell {c} is {:?}, but can a ball get there: {}", now[c], held[c]);
        // Only walls with something open beside them are left.
        let (col, row) = (c % WIDTH, c / WIDTH);
        let rows = row.saturating_sub(1)..=(row + 1).min(HEIGHT - 1);
        let mut near = rows.flat_map(|r| (col.saturating_sub(1)..=(col + 1).min(WIDTH - 1)).map(move |c| r * WIDTH + c));
        assert!(now[c] != Cell::Wall || near.any(|o| now[o] == Cell::Open), "a wall for nothing at {c}");
    }
    let count = |what| events.iter().filter(|&&e| e == what).count();
    assert_eq!((before.lives() - g.lives()) as usize, count(Event::Broke), "a life for each wall that broke");
    assert!(count(Event::Broke) + count(Event::Built) <= 1, "one wall can't do both");
    // A wall that breaks leaves nothing behind.
    assert_eq!(then != now, count(Event::Built) == 1, "the field changes when a wall is finished, and only then");
    let filled = |cells: &[Cell; CELLS]| cells.iter().filter(|&&c| c == Cell::Filled).count();
    assert!(count(Event::Filled) == 0 || filled(now) > filled(then));
    for (ended, [left, top, right, bottom]) in g.growing() {
        for &(x, y) in &balls {
            let into = (x + RADIUS - left).min(right - x + RADIUS).min(y + RADIUS - top).min(bottom - y + RADIUS);
            assert!(!ended || right == left || bottom == top || into < 0.06, "a ball is in a half that's done");
        }
    }
    events
}

/// Looks for a wall that would close off a lot, and wouldn't be hit even if it's a
/// little late. Then takes a moment to build it, and is later than that at times.
struct Player {
    rng: Rng,
    /// Seconds, at most.
    delay: f64,
}

impl Player {
    fn plan(&mut self, g: &Game) -> Option<(f64, f64, bool)> {
        let mut later = Vec::new();
        for part in [0.25, 0.5, 0.75] {
            let mut next = g.clone();
            next.advance(self.delay * part);
            later.push(next);
        }
        let mut best = (0, None);
        for _ in 0..30 {
            let (x, y) = (chance(&mut self.rng) * WIDTH as f64, chance(&mut self.rng) * HEIGHT as f64);
            let upright = self.rng.below(2) == 0;
            let gains = later.iter().map(|g| {
                let mut next = g.clone();
                next.build(x, y, upright, 0.0);
                while next.growing().next().is_some() {
                    next.advance(FRAME);
                }
                if next.lives() == g.lives() { next.percent() - g.percent() } else { 0 }
            });
            let gain = gains.min().unwrap();
            if gain > best.0 {
                best = (gain, Some((x, y, upright)));
            }
        }
        best.1
    }

    /// Returns how many seconds it took.
    fn play(&mut self, g: &mut Game, limit: f64) -> f64 {
        let mut seconds = 0.0;
        while !g.solved() && !g.over() && seconds < limit {
            let plan = self.plan(g);
            let mut wait = chance(&mut self.rng) * self.delay;
            while wait > 0.0 {
                advance(g, FRAME);
                wait -= FRAME;
                seconds += FRAME;
            }
            if let Some((x, y, upright)) = plan {
                g.build(x, y, upright, 1.0);
                while g.growing().next().is_some() {
                    advance(g, FRAME);
                    seconds += FRAME;
                }
            }
        }
        seconds
    }
}

/// Split into several tests, so they run side by side.
fn players_finish(level: u8, balls: &[u8]) {
    const GAMES: u64 = 20;
    for &balls in balls {
        let (mut won, mut time) = (0, 0.0);
        for seed in 0..GAMES {
            let mut player = Player { rng: Rng::new(seed ^ 0xc0), delay: 0.5 };
            let mut g = Game::new(level, balls, seed);
            // Closing off the last percent on Hard can take a cautious player several minutes.
            let seconds = player.play(&mut g, 900.0);
            assert!(g.solved() || g.over(), "stuck at {}% on level {level} with {balls} balls", g.percent());
            if g.solved() {
                won += 1;
                time += seconds;
            }
        }
        println!("level {level}, {balls} balls: won {won} of {GAMES}, {:.0} s", time / won as f64);
        assert!(won * 2 > GAMES, "level {level} is too hard with {balls} balls: won {won} of {GAMES}");
    }
}
#[test]
fn players_finish_easy_boards() {
    players_finish(0, &[2, 6, MOST_BALLS]);
}
#[test]
fn players_finish_medium_boards() {
    players_finish(1, &[2, 6, MOST_BALLS]);
}
#[test]
fn players_finish_hard_boards() {
    players_finish(2, &[2, 6]);
}
#[test]
fn players_finish_the_hardest_boards() {
    players_finish(2, &[MOST_BALLS]);
}

#[test]
fn careless_walls_are_fair_too() {
    // Walls anywhere, at any time, on screens of any speed.
    for seed in 0..200 {
        let mut rng = Rng::new(seed);
        let mut g = Game::new((seed % 3) as u8, 1 + (seed % MOST_BALLS as u64) as u8, seed);
        while !g.solved() && !g.over() {
            let (x, y) = (chance(&mut rng) * WIDTH as f64, chance(&mut rng) * HEIGHT as f64);
            let growing = g.growing().count() > 0;
            let built = g.build(x, y, rng.below(2) == 0, 1.0);
            assert!(!(growing && built), "a second wall at once");
            let frame = chance(&mut rng) * 0.3;
            advance(&mut g, frame);
        }
        assert_eq!(g.growing().count(), 0);
        let end = g.clone();
        assert!(g.advance(1.0).is_empty() && g == end && !g.build(10.0, 10.0, true, 1.0), "it went on after the end");
    }
}

#[test]
fn balls_keep_moving() {
    for seed in 0..60 {
        let mut rng = Rng::new(seed);
        let mut g = Game::new(2, 1 + (seed % MOST_BALLS as u64) as u8, seed);
        let mut player = Player { rng: Rng::new(seed), delay: 0.3 };
        player.play(&mut g, 4.0 + chance(&mut rng) * 20.0);
        if g.solved() || g.over() {
            continue;
        }
        // With room to move, each one covers all the ground its speed allows.
        let mut far = vec![0.0; g.balls().len()];
        for _ in 0..480 {
            let before: Vec<_> = g.balls().collect();
            g.advance(1.0 / 240.0);
            for ((a, b), far) in before.iter().zip(g.balls()).zip(&mut far) {
                *far += (a.0 - b.0).hypot(a.1 - b.1);
            }
        }
        let speed = LEVELS[2].speed;
        for (far, ball) in far.iter().zip(g.balls()) {
            let room = reach(g.cells(), &[cell_at(ball)]).iter().filter(|&&r| r).count();
            assert!(room < 12 || *far > 2.0 * speed * 0.9, "a ball went {far} of {} with {room} cells", 2.0 * speed);
        }
    }
}

#[test]
fn balls_always_bounce_off_each_other() {
    for seed in 0..100 {
        let mut g = Game::new((seed % 3) as u8, 2 + (seed % 9) as u8, seed);
        let speed = LEVELS[g.level() as usize].speed;
        let mut meetings = 0;
        let mut before: Vec<_> = g.balls().collect();
        let mut touching = vec![false; 100];
        for step in 0..240 * 20 {
            g.advance(1.0 / 240.0 + 1e-12);
            let now: Vec<_> = g.balls().collect();
            for (i, a) in now.iter().enumerate() {
                let went = (a.0 - before[i].0).hypot(a.1 - before[i].1);
                assert!(went < speed / 240.0 * 1.01, "a ball jumped");
                for (j, b) in now.iter().enumerate().skip(i + 1) {
                    let far = (a.0 - b.0).hypot(a.1 - b.1);
                    // One step is as far as they can get into each other.
                    assert!(far > 2.0 * RADIUS - 0.2, "balls are {far} apart at step {step} of {seed}");
                    let touch = far < 2.0 * RADIUS;
                    meetings += (touch && !touching[i * 10 + j]) as u32;
                    touching[i * 10 + j] = touch;
                }
            }
            before = now;
        }
        assert!(g.balls().len() < 5 || meetings > 0, "no two balls met in seed {seed}");
    }
}

#[test]
fn slow_screens_play_the_same_game() {
    let play = |frames: usize| {
        let mut g = Game::new(1, 5, 7);
        g.build(6.0, 9.0, true, 0.0);
        (0..frames).for_each(|_| drop(g.advance(2.0 / frames as f64)));
        (g.cells().to_vec(), g.lives(), g.balls().collect::<Vec<_>>())
    };
    let (cells, lives, balls) = play(240);
    for frames in [10, 40, 120] {
        let (c, l, b) = play(frames);
        assert!(c == cells && l == lives);
        for (a, b) in b.iter().zip(&balls) {
            assert!((a.0 - b.0).abs() < 0.06 && (a.1 - b.1).abs() < 0.06, "{a:?} and {b:?}");
        }
    }
}

#[test]
fn boards_have_the_balls_asked_for_and_restart_the_same() {
    for level in 0..LEVELS.len() as u8 {
        for balls in 1..=MOST_BALLS {
            let mut g = Game::new(level, balls, balls as u64);
            assert_eq!(g.balls().len(), balls as usize);
            assert_eq!(g.lives(), balls + LEVELS[level as usize].spare);
            let fresh = g.clone();
            assert!(!g.started());
            assert!((0..20).any(|i| g.build(2.0 + i as f64 * 0.8, 8.0, false, 0.0)));
            assert!(g.started());
            g.advance(0.2);
            g.restart();
            assert_eq!(g, fresh);
        }
    }
    assert_eq!(Game::new(0, 0, 1).balls().len(), 1);
    assert_eq!(Game::new(0, 200, 1).balls().len(), MOST_BALLS as usize);
}

#[test]
fn walls_go_where_they_are_aimed() {
    let g = Game::new(0, 1, 1);
    let a = g.aim(6.2, 9.9, true, 0.0).unwrap();
    assert_eq!((a.line, a.split, a.from, a.to), (6, 10, 0, HEIGHT as u8));
    let a = g.aim(6.2, 9.9, false, 0.0).unwrap();
    assert_eq!((a.line, a.split, a.from, a.to), (9, 6, 0, WIDTH as u8));
    // At the edges, one half has nowhere to go.
    let a = g.aim(0.1, 9.9, false, 0.0).unwrap();
    assert_eq!((a.split, a.from), (0, 0));
    for spot in [(-0.1, 3.0), (WIDTH as f64 + 0.1, 3.0), (3.0, HEIGHT as f64 + 0.1), (f64::NAN, 3.0)] {
        assert_eq!(g.aim(spot.0, spot.1, true, 0.0), None);
    }

    // A finger that lands on a wall gets the open cell beside it.
    let mut g = (0..).map(|s| Game::new(0, 1, s)).find_map(|mut g| {
        g.build(8.5, 13.0, true, 0.0);
        while g.growing().next().is_some() {
            g.advance(FRAME);
        }
        (g.lives() == 4 && !g.solved()).then_some(g)
    });
    let g = g.as_mut().unwrap();
    let held = if g.cells()[0] == Cell::Open { (8.1, 7) } else { (8.9, 9) };
    assert_eq!(g.aim(held.0, 5.5, true, 0.0), None);
    assert_eq!(g.aim(held.0, 5.5, true, 1.0).unwrap().line, held.1);
}

#[test]
fn saves_pick_up_in_motion() {
    for seed in 0..80 {
        let mut rng = Rng::new(seed);
        let mut g = Game::new((seed % 3) as u8, 2 + (seed % 8) as u8, seed);
        for _ in 0..200 {
            g.build(chance(&mut rng) * WIDTH as f64, chance(&mut rng) * HEIGHT as f64, rng.below(2) == 0, 0.0);
            g.advance(FRAME * 4.0);
            let mut back = Game::load(&g.save()).expect("a sound save");
            assert_eq!(back.save(), g.save());
            assert_eq!((back.growing().collect::<Vec<_>>(), back.lives()), (g.growing().collect(), g.lives()));
            // It goes on the same way from there.
            let mut on = g.clone();
            for g in [&mut back, &mut on] {
                (0..120).for_each(|_| drop(g.advance(1.0 / 240.0 + 1e-12)));
            }
            assert_eq!(back.cells(), on.cells());
        }
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut g = Game::new(1, 2, 5);
    g.build(5.0, 5.0, true, 0.0);
    g.advance(0.1);
    let good = g.save();
    assert!(Game::load(&good).is_some());
    for end in 0..good.len() {
        assert!(Game::load(&good[..end]).is_none());
    }
    let mut rng = Rng::new(9);
    for _ in 0..20_000 {
        let mut bad = good.clone();
        let at = rng.below(bad.len());
        bad[at] = rng.below(256) as u8;
        // Whatever still loads has to be playable.
        if let Some(mut g) = Game::load(&bad) {
            advance(&mut g, 0.2);
        }
    }
}
