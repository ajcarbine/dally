use dally_rng::Rng;
use dally_rubble::{Game, CELLS, HEIGHT, LAYOUTS, LIMIT, LINE, PADDLE_H, PADDLE_Y, RADIUS, ROW, ROWS, WIDTH};

const FRAME: f64 = 1.0 / 60.0;
const LEVELS: [u8; 3] = [0, 1, 2];

/// From 0 to 1.
fn chance(rng: &mut Rng) -> f64 {
    rng.below(1_000_000) as f64 / 1e6
}

/// Plays by aiming at a brick picked at random, off by up to `slip` of half the
/// paddle, and not getting there at all `misses` of the time.
struct Player {
    rng: Rng,
    slip: f64,
    misses: f64,
}

struct Played {
    seconds: f64,
    returns: u32,
    /// The longest the ball went without coming back or hitting anything.
    idle: f64,
}

impl Player {
    fn new(seed: u64, slip: f64, misses: f64) -> Self {
        Player { rng: Rng::new(seed), slip, misses }
    }

    /// Where on the paddle to take the ball, from -1 to 1.
    fn plan(&mut self, g: &Game, x: f64) -> f64 {
        let left: Vec<usize> = (0..CELLS).filter(|&c| g.bricks()[c] > 0).collect();
        let cell = left[self.rng.below(left.len())];
        let (bx, by) = ((cell % WIDTH) as f64 + 0.5, ((cell / WIDTH + g.lowered()) as f64 + 0.5) * ROW);
        let degrees = (bx - x).atan2(PADDLE_Y - RADIUS - by).to_degrees();
        (degrees / 60.0 + (chance(&mut self.rng) * 2.0 - 1.0) * self.slip).clamp(-0.95, 0.95)
    }

    fn play(&mut self, g: &mut Game, limit: f64) -> Played {
        let mut played = Played { seconds: 0.0, returns: 0, idle: 0.0 };
        let (mut idle, mut going_down, mut plan) = (0.0, false, None);
        while !g.over() && !g.solved() && played.seconds < limit {
            if !g.flying() {
                assert!(g.launch((chance(&mut self.rng) * 2.0 - 1.0) * LIMIT));
                plan = None;
            }
            let (x, y) = g.ball();
            if going_down && y > LINE {
                let spot = *plan.get_or_insert_with(|| {
                    if chance(&mut self.rng) < self.misses { f64::NAN } else { self.plan(g, x) }
                });
                let half = g.paddle().1 / 2.0 + RADIUS;
                g.steer(if spot.is_nan() { if x > 5.0 { 0.0 } else { 10.0 } } else { x - spot * half });
            }
            let hits = g.advance(FRAME);
            played.seconds += FRAME;
            let (_, now) = g.ball();
            assert!(now > g.lowered() as f64 * ROW && now < HEIGHT + 1.0, "left the board at {now}");
            let returned = going_down && now < y;
            going_down = now > y;
            if returned && y > LINE {
                played.returns += 1;
                plan = None;
            }
            idle = if hits.is_empty() && !(returned && y > LINE) && g.flying() { idle + FRAME } else { 0.0 };
            played.idle = played.idle.max(idle);
        }
        played
    }
}

#[test]
fn layouts_fit() {
    for (i, layout) in LAYOUTS.iter().enumerate() {
        assert!(layout.len() <= 9, "layout {i} is too deep");
        for row in layout.iter().filter(|r| !r.is_empty()) {
            assert!(row.len() == WIDTH && row.bytes().all(|k| b".123".contains(&k)), "layout {i}: {row}");
        }
        for level in LEVELS {
            let g = Game::with_layout(level, i);
            assert!(!g.solved() && !g.over() && !g.started());
        }
    }
}

/// With a player who never misses, every layout can be cleared at every level,
/// and the ball is never away for long.
#[test]
fn every_board_can_be_cleared() {
    for level in LEVELS {
        for layout in 0..LAYOUTS.len() {
            let mut idle: f64 = 0.0;
            let cleared = (0..20).filter(|&seed| {
                let mut g = Game::with_layout(level, layout);
                let played = Player::new(seed, 0.1, 0.0).play(&mut g, 1200.0);
                idle = idle.max(played.idle);
                assert!(g.solved() || g.over(), "level {level}, layout {layout}, seed {seed}: went on for 20 minutes");
                g.solved()
            }).count();
            assert!(cleared > 0, "level {level}, layout {layout}: never cleared");
            assert!(idle < 9.0, "level {level}, layout {layout}: {idle} s with nothing happening");
        }
    }
}

/// How hard each level is for a careful player and a careless one. Run with
/// `--nocapture` to see it.
#[test]
fn levels_get_harder() {
    let mut rates = Vec::new();
    for (name, slip, misses) in [("careful", 0.25, 0.02), ("careless", 0.5, 0.08)] {
        for level in LEVELS {
            let (mut won, mut crushed, mut seconds, mut returns, mut rows) = (0, 0, 0.0, 0, 0);
            let games = 20 * LAYOUTS.len();
            for i in 0..games {
                let mut g = Game::with_layout(level, i);
                let played = Player::new(i as u64, slip, misses).play(&mut g, 3600.0);
                won += g.solved() as u32;
                crushed += g.crushed() as u32;
                seconds += played.seconds;
                returns += played.returns;
                rows += g.lowered();
            }
            let n = games as f64;
            println!(
                "{name}, level {level}: won {:.0}%, crushed {:.0}%, {:.0} s, {:.0} returns, {:.1} rows down",
                100.0 * won as f64 / n, 100.0 * crushed as f64 / n, seconds / n, returns as f64 / n, rows as f64 / n
            );
            rates.push(won);
        }
    }
    for r in rates.chunks(3) {
        assert!(r[0] > r[1] && r[1] > r[2], "{rates:?}");
    }
}

/// The same moves give the same game, however the time is cut up.
#[test]
fn slow_screens_play_the_same_game() {
    let run = |frames: usize| {
        let mut g = Game::with_layout(1, 0);
        g.launch(20.0);
        g.steer(3.0);
        let mut hits = Vec::new();
        for _ in 0..3 * frames {
            hits.extend(g.advance(1.0 / frames as f64));
        }
        (hits, g.ball())
    };
    let (hits, (x, y)) = run(240);
    assert!(!hits.is_empty());
    for frames in [30, 60, 144] {
        let (other, (ox, oy)) = run(frames);
        assert_eq!(hits, other);
        assert!((x - ox).hypot(y - oy) < 0.06, "at {frames} frames a second");
    }
}

#[test]
fn the_paddle_aims() {
    for spot in [-0.9, -0.4, 0.0, 0.4, 0.9] {
        let mut g = Game::with_layout(0, 0);
        g.launch(0.0);
        for frame in 0.. {
            assert!(frame < 2000, "never came back");
            let (x, y) = g.ball();
            g.steer(x - spot * (g.paddle().1 / 2.0 + RADIUS));
            g.advance(FRAME);
            let (nx, ny) = g.ball();
            if y > LINE && ny < y && g.bricks() != Game::with_layout(0, 0).bricks() {
                // Now it's on the way up. Only the side it went to matters here.
                g.advance(FRAME);
                let (after, _) = g.ball();
                assert!(spot == 0.0 || (after - nx).signum() == f64::signum(spot), "{spot}");
                break;
            }
        }
    }
}

#[test]
fn launches_from_the_middle_where_its_aimed() {
    for degrees in [-500.0, -70.0, -20.0, 0.0, 33.0, 70.0, 90.0] {
        let mut g = Game::with_layout(1, 0);
        g.steer(1.0);
        assert_eq!((g.paddle().0, g.ball().0), (5.0, 5.0));
        assert!(!g.launch(f64::NAN) && g.launch(degrees));
        g.advance(0.2);
        let went = (g.ball().0 - 5.0).atan2(PADDLE_Y - RADIUS - g.ball().1).to_degrees();
        assert!((went - f64::clamp(degrees, -LIMIT, LIMIT)).abs() < 1e-6, "{degrees} went {went}");
    }
}

/// How far the ball's middle is from the nearest point of the paddle.
fn gap(g: &Game) -> f64 {
    let ((x, y), (paddle, width)) = (g.ball(), g.paddle());
    let dx = (x - paddle).abs() - width / 2.0;
    let dy = (PADDLE_Y - y).max(y - PADDLE_Y - PADDLE_H);
    dx.max(0.0).hypot(dy.max(0.0))
}

/// A new board with the ball on its way down, and the paddle somewhere.
fn falling(level: u8, paddle: f64, x: f64, y: f64, degrees: f64) -> Game {
    let mut g = Game::with_layout(level, 0);
    g.launch(degrees);
    let mut save = g.save();
    let numbers = save.len() - 5 * 8;
    let read = |save: &[u8], i: usize| f64::from_le_bytes(save[numbers + 8 * i..][..8].try_into().unwrap());
    let down = -read(&save, 4);
    for (i, v) in [(0, paddle), (1, x), (2, y), (4, down)] {
        save[numbers + 8 * i..][..8].copy_from_slice(&f64::to_le_bytes(v));
    }
    Game::load(&save).expect("a good save")
}

/// However late or fast the paddle comes, it never passes through the ball. If
/// it touches it, the ball goes back up, and that's one bounce.
#[test]
fn the_paddle_is_solid() {
    let (mut reached, mut saved) = (0, 0);
    for level in LEVELS {
        for screen in [30.0, 60.0, 144.0] {
            for (way, x) in [(1.0, 5.0), (-1.0, 5.0), (1.0, 9.7), (-1.0, 0.3)] {
                for (depth, speed) in (0..15).flat_map(|d| [5.0, 20.0, 60.0, 400.0].map(|s| (d as f64 * 0.05, s))) {
                    let what = format!("level {level}, {screen} Hz, {depth} deep at {speed}, going {way} to {x}");
                    let y = PADDLE_Y - RADIUS + depth;
                    let width = Game::with_layout(level, 0).paddle().1;
                    let mut g = falling(level, x - way * (width / 2.0 + RADIUS + 0.05), x, y, 20.0);
                    let mut spot = g.paddle().0;
                    let mut touched = false;
                    while g.flying() && g.ball().1 > LINE {
                        spot += way * speed / screen;
                        g.steer(spot);
                        let was = g.ball().1;
                        g.advance(1.0 / screen + 1e-9);
                        if g.flying() {
                            touched |= g.ball().1 < was;
                            assert!(gap(&g) > RADIUS - 0.06, "{what}: {} into the paddle", RADIUS - gap(&g));
                        }
                    }
                    if speed >= 60.0 {
                        reached += 1;
                        assert!(touched, "{what}: went through");
                    }
                    if touched {
                        saved += 1;
                        assert!(g.flying(), "{what}: lost after a touch");
                        assert_eq!(g.bounces().0, (level > 0) as u8, "{what}: counted wrong");
                    }
                }
            }
        }
    }
    println!("{saved} balls saved by an edge, {reached} of them by a fast one");
}

/// Beside a wall, the paddle can slide out far enough to send the ball well
/// away from it.
#[test]
fn the_paddle_aims_beside_the_walls() {
    for level in LEVELS {
        for (wall, inward) in [(0.0, 1.0), (WIDTH as f64, -1.0)] {
            let mut g = falling(level, wall - 9.0 * inward, wall + inward * (RADIUS + 0.01), 11.0, 0.0);
            let mut step = || {
                let was = g.ball();
                g.advance(1.0 / 240.0 + 1e-9);
                assert!(g.flying(), "level {level}: missed beside {wall}");
                (g.ball().0 - was.0, g.ball().1 - was.1)
            };
            while step().1 > 0.0 {}
            let (dx, dy) = step();
            let degrees = (dx * inward).atan2(-dy).to_degrees();
            assert!(degrees > 45.0, "level {level}: only {degrees} degrees from {wall}");
        }
    }
}

#[test]
fn a_missed_ball_comes_back_until_there_are_none() {
    let mut g = Game::with_layout(2, 0);
    let whole = *g.bricks();
    for left in [2, 1, 0] {
        assert!(!g.over());
        assert!(g.launch(30.0) && !g.launch(30.0));
        while g.flying() {
            let (x, _) = g.ball();
            g.steer(if x > 5.0 { 0.0 } else { 10.0 });
            g.advance(FRAME);
        }
        assert_eq!(g.balls(), left);
    }
    assert!(g.over() && !g.launch(0.0) && g.started());
    assert_ne!(*g.bricks(), whole);
    g.restart();
    assert!(!g.over() && !g.started() && *g.bricks() == whole);
}

#[test]
fn the_top_comes_down_only_off_the_paddle() {
    for level in LEVELS {
        let mut g = Game::with_layout(level, 5);
        let patience = g.bounces().1;
        assert_eq!(patience == 0, level == 0);
        let mut rows = 0;
        for _ in 0..20_000 {
            if g.over() || g.solved() || rows == 6 {
                break;
            }
            if !g.flying() {
                g.launch(0.0);
            }
            let (x, _) = g.ball();
            g.steer(x - 0.4);
            g.advance(FRAME);
            if g.lowered() > rows {
                rows += 1;
                assert_eq!((g.lowered(), g.bounces().0), (rows, 0));
                assert!(g.ball().1 > LINE);
            }
        }
        assert_eq!(rows == 0, level == 0);
    }
}

#[test]
fn bricks_past_the_line_end_the_board() {
    // Keep the ball in one corner, clear of the bricks, by never aiming at them.
    let mut g = Game::with_layout(2, 0);
    let mut rng = Rng::new(3);
    for _ in 0..100_000 {
        if g.over() || g.solved() {
            break;
        }
        if !g.flying() {
            g.launch(0.0);
        }
        let (x, _) = g.ball();
        g.steer(x + if rng.below(2) == 0 { 0.9 } else { -0.9 });
        g.advance(FRAME);
    }
    if g.crushed() {
        let lowest = g.bricks().iter().rposition(|&k| k > 0).unwrap() / WIDTH;
        assert_eq!(lowest + g.lowered(), ROWS);
        assert!(!g.flying() && !g.launch(0.0));
    }
}

#[test]
fn saves_carry_on_where_they_were() {
    let mut g = Game::with_layout(1, 3);
    assert_eq!(Game::load(&g.save()), Some(g.clone()));
    g.launch(-40.0);
    for i in 0..2000 {
        let (x, _) = g.ball();
        g.steer(x + 0.3);
        // Whole steps, so there's no part of one to lose.
        g.advance(1.0 / 60.0 + 1e-9);
        if i % 50 == 0 {
            let old = Game::load(&g.save()).expect("a good save");
            assert_eq!((old.bricks(), old.balls(), old.bounces(), old.lowered()), (g.bricks(), g.balls(), g.bounces(), g.lowered()));
            let ((ax, ay), (bx, by)) = (old.ball(), g.ball());
            assert!((ax - bx).hypot(ay - by) < 0.05);
        }
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut g = Game::with_layout(2, 6);
    g.launch(0.0);
    g.advance(0.2);
    let good = g.save();
    assert!(Game::load(&good).is_some());
    for n in 0..good.len() {
        assert_eq!(Game::load(&good[..n]), None);
    }
    let mut rng = Rng::new(9);
    for _ in 0..20_000 {
        let mut bad = good.clone();
        for _ in 0..1 + rng.below(3) {
            let at = rng.below(bad.len());
            bad[at] = rng.below(256) as u8;
        }
        // Whatever loads has to be playable.
        if let Some(mut g) = Game::load(&bad) {
            for _ in 0..20 {
                g.launch(0.0);
                g.advance(0.25);
            }
        }
    }
}

#[test]
fn a_new_board_has_a_new_layout() {
    let g = Game::new(0, 1);
    for seed in 0..200 {
        assert_ne!(g.another(1, seed).layout(), g.layout());
    }
    assert_eq!(Game::new(9, 1).level(), 2);
}
