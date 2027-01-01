use dally_rng::Rng;
use dally_rubble::generate::{self, Board, STYLES};
use dally_rubble::layouts::FRIEZES;
use dally_rubble::{
    Brick, Event, Game, Kind, Power, CELLS, HEIGHT, HIDDEN, LAYOUTS, LIMIT, LINE, MOST_BALLS, PADDLE_H, PADDLE_Y, RADIUS, ROW,
    ROWS, VIEW, WIDTH,
};

const FRAME: f64 = 1.0 / 60.0;
const LEVELS: [u8; 3] = [0, 1, 2];
/// Where the bricks start in a save.
const HEAD: usize = 21;

/// A board drawn by hand, with no power-ups.
fn plain(level: u8, layout: usize) -> Game {
    Game::with_board(level, &Board::drawn(layout), None)
}

/// The first ball.
fn ball(g: &Game) -> (f64, f64) {
    g.in_play()[0]
}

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

#[derive(Default)]
struct Played {
    seconds: f64,
    returns: u32,
    /// The longest without a ball coming back or breaking anything.
    idle: f64,
    caught: u32,
    /// The most balls in play.
    most: usize,
    /// The furthest a ball got into a brick, and how long any spent above them all.
    pressed: f64,
    above: f64,
}

/// The upper side of a row of cells.
fn top_of(g: &Game, row: usize) -> f64 {
    (row as f64 - HIDDEN as f64) * ROW + g.depth()
}

/// How far any ball is into a brick, or past the top.
fn overlap(g: &Game) -> f64 {
    let still = (0..CELLS).filter(|&c| g.bricks()[c].is_some()).map(|c| (c / WIDTH, (c % WIDTH) as f64));
    let sliding = g.movers().filter(|m| m.0.is_some()).map(|(_, row, x)| (row, x));
    let bricks: Vec<(f64, f64)> = still.chain(sliding).map(|(row, x)| (x, top_of(g, row))).collect();
    let mut worst: f64 = 0.0;
    for (x, y) in g.in_play() {
        worst = worst.max(RADIUS - y);
        for &(left, top) in &bricks {
            let (dx, dy) = (x - x.clamp(left, left + 1.0), y - y.clamp(top, top + ROW));
            worst = worst.max(RADIUS - dx.hypot(dy));
        }
    }
    worst
}

impl Player {
    fn new(seed: u64, slip: f64, misses: f64) -> Self {
        Player { rng: Rng::new(seed), slip, misses }
    }

    /// Where on the paddle to take the ball, from -1 to 1.
    fn plan(&mut self, g: &Game, x: f64) -> f64 {
        if self.rng.below(10) == 0 {
            // Any angle, in case the brick it wants is behind a solid one.
            return chance(&mut self.rng) * 1.9 - 0.95;
        }
        let breakable = |b: &Option<Brick>| b.is_some_and(|b| b.kind != Kind::Solid);
        let still = (0..CELLS).filter(|&c| breakable(&g.bricks()[c])).map(|c| (c / WIDTH, (c % WIDTH) as f64));
        let sliding = g.movers().filter(|m| m.0.is_some()).map(|(_, row, x)| (row, x));
        // Of those in view. There's always one, or one on its way.
        let mut left: Vec<(usize, f64)> = still.chain(sliding).collect();
        if left.iter().any(|&(row, _)| top_of(g, row) > -0.1) {
            left.retain(|&(row, _)| top_of(g, row) > -0.1);
        }
        let (row, bx) = left[self.rng.below(left.len())];
        let by = top_of(g, row) + 0.5 * ROW;
        let degrees = (bx + 0.5 - x).atan2(PADDLE_Y - RADIUS - by).to_degrees();
        (degrees / 60.0 + (chance(&mut self.rng) * 2.0 - 1.0) * self.slip).clamp(-0.95, 0.95)
    }

    fn play(&mut self, g: &mut Game, limit: f64) -> Played {
        let mut played = Played::default();
        let (mut idle, mut plan) = (0.0, None);
        let mut before = g.in_play();
        while !g.over() && !g.solved() && played.seconds < limit {
            if !g.flying() {
                assert!(g.launch((chance(&mut self.rng) * 2.0 - 1.0) * LIMIT));
                before = g.in_play();
                plan = None;
            }
            // Go to the lowest ball on its way down, or failing that, to a power-up.
            let now = g.in_play();
            let coming = now.iter().zip(&before).filter(|(n, b)| n.1 > b.1 && n.1 > LINE - 1.0).map(|(n, _)| *n);
            let coming = coming.max_by(|a, b| a.1.total_cmp(&b.1));
            before = now;
            if let Some((x, _)) = coming {
                let spot = *plan.get_or_insert_with(|| {
                    if chance(&mut self.rng) < self.misses { f64::NAN } else { self.plan(g, x) }
                });
                let half = g.paddle().1 / 2.0 + RADIUS;
                g.steer(if spot.is_nan() { if x > 5.0 { 0.0 } else { 10.0 } } else { x - spot * half });
            } else {
                plan = None;
                if let Some(d) = g.drops().iter().max_by(|a, b| a.y.total_cmp(&b.y)) {
                    g.steer(d.x);
                }
            }
            let events = g.advance(FRAME);
            played.seconds += FRAME;
            played.caught += events.iter().filter(|e| matches!(e, Event::Caught(_))).count() as u32;
            let now = g.in_play();
            if g.flying() {
                played.most = played.most.max(now.len());
                played.pressed = played.pressed.max(overlap(g));
                let highest = (0..CELLS).find(|&c| g.bricks()[c].is_some()).map_or(HEIGHT, |c| top_of(g, c / WIDTH));
                played.above += if now.iter().any(|n| n.1 < highest) { FRAME } else { 0.0 };
            }
            for (x, y) in &now {
                assert!(*y > 0.0 && *y < HEIGHT + 1.0 && *x > 0.0 && *x < WIDTH as f64, "left the board at {x}, {y}");
            }
            let returned = coming.is_some_and(|c| now.iter().any(|n| n.1 < c.1 && n.1 > LINE && (n.0 - c.0).abs() < 0.8));
            played.returns += returned as u32;
            let solid = |e: &Event| matches!(e, Event::Hit(_, Some(b)) if b.kind == Kind::Solid);
            let broke = events.iter().any(|e| !matches!(e, Event::Bounced(_)) && !solid(e));
            idle = if broke || returned || !g.flying() { 0.0 } else { idle + FRAME };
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
            assert!(row.len() == WIDTH && row.bytes().all(|k| b".123*#~=".contains(&k)), "layout {i}: {row}");
        }
        for level in LEVELS {
            let g = plain(level, i);
            assert!(g.bricks()[..HIDDEN * WIDTH].iter().all(|b| b.is_none()));
            assert!(!g.solved() && !g.over() && !g.started());
        }
        assert!(all_in_reach(&plain(0, i)), "layout {i}: a brick is shut in");
    }
    for (i, rows) in FRIEZES.iter().enumerate() {
        assert!((1..=HIDDEN).contains(&rows.len()), "frieze {i}");
        for row in *rows {
            assert!(row.len() == WIDTH && row.bytes().all(|k| b".abc*".contains(&k)), "frieze {i}: {row}");
            assert!(row.bytes().any(|k| k != b'.'), "frieze {i}: an empty row looks like the end");
        }
    }
}

/// A ball has a way to every brick from below, once those in its way are broken.
fn all_in_reach(g: &Game) -> bool {
    let solid = |c: usize| g.bricks()[c].is_some_and(|b| b.kind == Kind::Solid);
    let mut reached = [false; CELLS];
    let mut next: Vec<usize> = (CELLS - WIDTH..CELLS).collect();
    while let Some(c) = next.pop() {
        if solid(c) || std::mem::replace(&mut reached[c], true) {
            continue;
        }
        let (r, col) = (c / WIDTH, c % WIDTH);
        next.extend([(r > 0).then(|| c - WIDTH), (r + 1 < ROWS).then(|| c + WIDTH)].into_iter().flatten());
        next.extend([(col > 0).then(|| c - 1), (col + 1 < WIDTH).then(|| c + 1)].into_iter().flatten());
    }
    (0..CELLS).all(|c| solid(c) || g.bricks()[c].is_none() || reached[c])
}

/// With a player who never misses, every layout can be cleared at every level,
/// and no ball goes long without doing something.
#[test]
fn every_board_can_be_cleared() {
    let worst = at_once(LEVELS, |level| {
        let mut worst: f64 = 0.0;
        for layout in 0..LAYOUTS.len() {
            let cleared = (0..20).filter(|&seed| {
                let mut g = Game::with_board(level, &Board::drawn(layout), Some(seed));
                let played = Player::new(seed, 0.1, 0.0).play(&mut g, 1200.0);
                worst = worst.max(played.idle);
                assert!(played.idle < 12.0, "level {level}, layout {layout}, seed {seed}: {} s with nothing happening", played.idle);
                assert!(g.solved() || g.over(), "level {level}, layout {layout}, seed {seed}: went on for 20 minutes");
                g.solved()
            }).count();
            assert!(cleared > 0, "level {level}, layout {layout}: never cleared");
        }
        worst
    });
    println!("at most {worst:.1?} s with nothing happening");
}

/// Plays each of these on a thread of its own.
fn at_once<T: Send, R: Send>(all: impl IntoIterator<Item = T>, play: impl Fn(T) -> R + Sync) -> Vec<R> {
    let play = &play;
    std::thread::scope(|s| {
        let running: Vec<_> = all.into_iter().map(|one| s.spawn(move || play(one))).collect();
        running.into_iter().map(|r| r.join().expect("no failures")).collect()
    })
}

/// The same seed gives the same board, and all of them are fit to play.
#[test]
fn generated_boards_are_sound() {
    for seed in 0..2000 {
        let made = generate::board(seed);
        assert_eq!(made, generate::board(seed));
        for c in 0..CELLS {
            assert_eq!(made.bricks[c].is_some(), (1..=10).contains(&made.paints[c]), "board {seed}: a color without a brick");
        }
        let count = made.bricks.iter().flatten().filter(|b| b.kind != Kind::Solid).count();
        assert!((36..=104).contains(&count), "board {seed} has {count} bricks to break");
        assert!((0..WIDTH).any(|c| made.bricks[(HIDDEN - 1) * WIDTH + c].is_some()), "board {seed}: nothing above");
        assert!((0..WIDTH).all(|c| made.bricks[HIDDEN * WIDTH + c].is_none()), "board {seed}: no way over the top row");
        let g = Game::with_board(1, &made, Some(seed));
        assert!(!g.solved() && !g.over() && !g.started());
        assert!(all_in_reach(&g), "board {seed}: a brick is shut in");
        assert_eq!(g.paints(), &made.paints);
        assert_eq!(g.mover_paints().count(), g.movers().count());
        assert_eq!(Game::load(&g.save()), Some(g));
    }
}

/// The player who never misses clears generated boards too.
#[test]
fn generated_boards_can_be_cleared() {
    at_once(LEVELS, |level| {
        let (mut worst, mut longest, mut again): (f64, f64, u32) = (0.0, 0.0, 0);
        let (mut most, mut pressed): (usize, f64) = (0, 0.0);
        for seed in 0..300 {
            let made = generate::board(seed);
            let cleared = (0..20).any(|turn| {
                let mut g = Game::with_board(level, &made, Some(seed));
                let played = Player::new(seed + 1000 * turn, 0.1, 0.0).play(&mut g, 1200.0);
                worst = worst.max(played.idle);
                longest = longest.max(played.seconds);
                most = most.max(played.most);
                pressed = pressed.max(played.pressed);
                assert!(played.pressed < 0.12, "level {level}, board {seed}: a ball {} into a brick", played.pressed);
                again += (!g.solved()) as u32;
                assert!(played.idle < 12.0, "level {level}, board {seed}: {} s with nothing happening", played.idle);
                assert!(g.solved() || g.over(), "level {level}, board {seed}: went on for 20 minutes");
                g.solved()
            });
            assert!(cleared, "level {level}, board {seed}: never cleared");
        }
        println!(
            "level {level}: at most {worst:.1} s with nothing happening, {longest:.0} s in all, {most} balls, and {pressed:.3} into a brick; {again} lost along the way"
        );
    });
}

/// How hard each level is for a careful player and a careless one, with and
/// without power-ups. Run with `--nocapture` to see it.
#[test]
fn levels_get_harder() {
    let players = [("careful", 0.25, 0.02), ("careless", 0.5, 0.08)];
    let ways = players.into_iter().flat_map(|p| LEVELS.into_iter().flat_map(move |l| [false, true].map(|powered| (p, l, powered))));
    let rates = at_once(ways, |((name, slip, misses), level, powered)| {
        let (mut won, mut crushed, mut all) = (0, 0, Played::default());
        let games = 400;
        for i in 0..games {
            let mut g = Game::with_board(level, &generate::board(i), powered.then_some(i));
            let played = Player::new(i, slip, misses).play(&mut g, 3600.0);
            won += g.solved() as u32;
            crushed += g.crushed() as u32;
            all.seconds += played.seconds;
            all.returns += played.returns;
            all.caught += played.caught;
            all.above += played.above;
            all.most += played.most;
        }
        let n = games as f64;
        println!(
            "{name}, level {level}, {}: won {:.0}%, crushed {:.0}%, {:.0} s, {:.0} returns, {:.1} caught, {:.0} s above, {:.1} balls at most",
            if powered { "power-ups" } else { "plain" },
            100.0 * won as f64 / n, 100.0 * crushed as f64 / n, all.seconds / n, all.returns as f64 / n, all.caught as f64 / n,
            all.above / n, all.most as f64 / n
        );
        won
    });
    for r in rates.chunks(6) {
        assert!(r[1] >= r[3] && r[3] > r[5], "{rates:?}");
        assert!(r[3] > r[2] && r[5] > r[4], "power-ups should help: {rates:?}");
    }
}

/// The same moves give the same game, however the time is cut up.
#[test]
fn slow_screens_play_the_same_game() {
    let run = |frames: usize| {
        let mut g = plain(1, 0);
        g.launch(20.0);
        g.steer(3.0);
        let mut hits = Vec::new();
        for _ in 0..3 * frames {
            hits.extend(g.advance(1.0 / frames as f64));
        }
        (hits, ball(&g))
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
        let mut g = plain(0, 0);
        g.launch(0.0);
        for frame in 0.. {
            assert!(frame < 2000, "never came back");
            let (x, y) = ball(&g);
            g.steer(x - spot * (g.paddle().1 / 2.0 + RADIUS));
            g.advance(FRAME);
            let (nx, ny) = ball(&g);
            if y > LINE && ny < y && g.bricks() != plain(0, 0).bricks() {
                // Now it's on the way up. Only the side it went to matters here.
                g.advance(FRAME);
                let (after, _) = ball(&g);
                assert!(spot == 0.0 || (after - nx).signum() == f64::signum(spot), "{spot}");
                break;
            }
        }
    }
}

#[test]
fn launches_from_the_middle_where_its_aimed() {
    for degrees in [-500.0, -70.0, -20.0, 0.0, 33.0, 70.0, 90.0] {
        let mut g = plain(1, 0);
        g.steer(1.0);
        assert_eq!((g.paddle().0, ball(&g).0), (5.0, 5.0));
        assert!(!g.launch(f64::NAN) && g.launch(degrees));
        g.advance(0.2);
        let went = (ball(&g).0 - 5.0).atan2(PADDLE_Y - RADIUS - ball(&g).1).to_degrees();
        assert!((went - f64::clamp(degrees, -LIMIT, LIMIT)).abs() < 1e-6, "{degrees} went {went}");
    }
}

/// How far the ball's middle is from the nearest point of the paddle.
fn gap(g: &Game) -> f64 {
    let ((x, y), (paddle, width)) = (ball(g), g.paddle());
    let dx = (x - paddle).abs() - width / 2.0;
    let dy = (PADDLE_Y - y).max(y - PADDLE_Y - PADDLE_H);
    dx.max(0.0).hypot(dy.max(0.0))
}

/// Where the numbers start in the save of a board with nothing but one ball in
/// motion: the paddle, how far the bricks have come, the wider paddle, the last
/// bounce that counted, then the ball.
fn numbers(save: &[u8]) -> usize {
    save.len() - 8 * 8
}
fn put(save: &mut [u8], i: usize, v: f64) {
    let at = numbers(save) + 8 * i;
    save[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// A new board with the ball on its way down, and the paddle somewhere.
fn falling(level: u8, paddle: f64, x: f64, y: f64, degrees: f64) -> Game {
    let mut g = plain(level, 0);
    g.launch(degrees);
    let mut save = g.save();
    let at = numbers(&save) + 8 * 7;
    let up = f64::from_le_bytes(save[at..].try_into().unwrap());
    for (i, v) in [(0, paddle), (4, x), (5, y), (7, -up)] {
        put(&mut save, i, v);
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
                    let width = plain(level, 0).paddle().1;
                    let mut g = falling(level, x - way * (width / 2.0 + RADIUS + 0.05), x, y, 20.0);
                    let mut spot = g.paddle().0;
                    let mut touched = false;
                    while g.flying() && ball(&g).1 > LINE {
                        spot += way * speed / screen;
                        g.steer(spot);
                        let was = ball(&g).1;
                        g.advance(1.0 / screen + 1e-9);
                        if g.flying() {
                            touched |= ball(&g).1 < was;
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
                let was = ball(&g);
                g.advance(1.0 / 240.0 + 1e-9);
                assert!(g.flying(), "level {level}: missed beside {wall}");
                (ball(&g).0 - was.0, ball(&g).1 - was.1)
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
    let mut g = plain(2, 0);
    let whole = *g.bricks();
    for left in [2, 1, 0] {
        assert!(!g.over());
        assert!(g.launch(30.0) && !g.launch(30.0));
        while g.flying() {
            let (x, _) = ball(&g);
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
fn bounces_bring_the_bricks_down() {
    for level in LEVELS {
        let mut g = plain(level, 5);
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
            let (x, _) = ball(&g);
            g.steer(x - 0.4);
            g.advance(FRAME);
            if level == 0 {
                // The lowest ones never go past where the lowest started.
                let lowest = |g: &Game| g.bricks().iter().rposition(|b| b.is_some()).map_or(0, |c| c / WIDTH);
                assert!(lowest(&g) + g.lowered() <= lowest(&plain(0, 5)));
            } else if g.lowered() > rows {
                rows += 1;
                assert_eq!((g.lowered(), g.bounces().0), (rows, 0));
                assert!(ball(&g).1 > LINE);
            }
        }
        assert_eq!(rows == 0, level == 0);
    }
}

/// One bounce short of a brick going past the line, with this many balls left.
fn about_to_be_crushed(level: u8, balls: u8) -> Vec<u8> {
    let mut save = board(level, &["", "1.........", "", "", "", "", "", "", "....1....."], &[], 1.5).save();
    (save[3], save[4], save[5]) = (balls, 5, (VIEW - 9) as u8);
    put(&mut save, 1, (VIEW - 9) as f64 * ROW);
    save
}

/// A brick past the line ends the game, whatever balls are left.
#[test]
fn bricks_past_the_line_end_the_game() {
    for level in [1, 2] {
        for balls in [1, 2, 9] {
            let mut g = Game::load(&about_to_be_crushed(level, balls)).expect("a good save");
            while g.flying() {
                assert!(!g.over());
                g.steer(ball(&g).0 + 0.5);
                g.advance(1.0 / 240.0 + 1e-9);
            }
            assert!(g.over() && g.crushed() && !g.solved() && !g.launch(0.0));
            assert_eq!(g.balls(), balls);
            assert_eq!(Game::load(&g.save()), Some(g));
        }
    }
}

/// Points are for hits that bricks take, from a ball or a burst.
#[test]
fn hits_make_points() {
    let solid = |b: &Option<Brick>| b.is_some_and(|b| b.kind == Kind::Solid);
    for seed in 0..30 {
        let mut g = Game::new((seed % 3) as u8, seed);
        let hits = |g: &Game| -> u32 {
            let movers: Vec<_> = g.movers().map(|m| m.0).collect();
            g.bricks().iter().copied().chain(movers).filter(|b| !solid(b)).flatten().map(|b| b.hits as u32).sum()
        };
        let whole = hits(&g);
        assert_eq!(g.points(), 0);
        Player::new(seed, 0.2, 0.05).play(&mut g, 30.0);
        // A striped brick that gives way takes one that wasn't counted.
        assert!((10 * (whole - hits(&g))..=10 * (whole - hits(&g)) + 20).contains(&g.points()), "seed {seed}");
        assert!(g.points() > 0);
    }
}

#[test]
fn balls_and_points_carry_over_to_the_next_board() {
    for level in LEVELS {
        let mut g = Game::new(level, 5);
        for cleared in 0..3 {
            assert_eq!((g.cleared(), g.started()), (cleared, false));
            let whole = g.clone();
            while !g.solved() {
                g.restart();
                assert_eq!(g, whole, "starting over brings back what the board began with");
                Player::new(cleared as u64, 0.1, 0.0).play(&mut g, 1200.0);
            }
            assert_eq!(Game::load(&g.save()), Some(g.clone()));
            let next = g.next(cleared as u64);
            assert_eq!((next.level(), next.balls(), next.points()), (level, g.balls(), g.points()));
            assert_ne!(next.style(), g.style());
            assert_eq!(Game::load(&next.save()), Some(next.clone()));
            g = next;
        }
        let new = g.another(level, 1);
        assert_eq!((new.cleared(), new.points(), new.balls()), (0, 0, Game::new(level, 1).balls()));
    }
}

/// How many boards a game gets through, for a careful player and a careless one.
/// Run with `--nocapture` to see it.
#[test]
fn harder_games_are_shorter() {
    let players = [("careful", 0.25, 0.02), ("careless", 0.5, 0.08)];
    let ways = players.into_iter().flat_map(|p| LEVELS.into_iter().map(move |l| (p, l)));
    let most = 10;
    let cleared = at_once(ways, |((name, slip, misses), level)| {
        let mut games: Vec<(u16, f64, u32)> = (0..30)
            .map(|i| {
                let mut g = Game::new(level, i);
                let mut player = Player::new(i, slip, misses);
                let mut seconds = player.play(&mut g, 3600.0).seconds;
                while g.solved() && g.cleared() + 1 < most {
                    g = g.next(1000 * i + g.cleared() as u64);
                    seconds += player.play(&mut g, 3600.0).seconds;
                }
                (g.cleared() + g.solved() as u16, seconds, g.points())
            })
            .collect();
        games.sort_by_key(|g| g.0);
        let (boards, seconds, points) = games[games.len() / 2];
        let on = games.iter().filter(|g| g.0 == most).count();
        println!("{name}, level {level}: {boards} boards, {:.0} min, and {points} points; {on} of {} cleared {most}", seconds / 60.0, games.len());
        games.iter().map(|g| g.0 as u32).sum::<u32>()
    });
    assert!(cleared[3] > cleared[4] && cleared[4] > cleared[5], "{cleared:?}");
}

/// Made by version 4, with three balls and a power-up in motion.
#[test]
fn reads_saves_from_before_there_were_points() {
    let old = include_bytes!("saves/v4.save");
    let g = Game::load(old).expect("a good save");
    assert_eq!((g.in_play().len(), g.drops().len(), g.balls(), g.lowered(), g.bounces()), (3, 1, 6, 5, (2, 6)));
    assert_eq!((g.points(), g.cleared()), (0, 0));
    let (x, y) = ball(&g);
    assert!((x - 4.838843762198712).hypot(y - 11.134052943010266) < 1e-9);
    assert!(Game::load(&old[..old.len() - 1]).is_none());
}

#[test]
fn saves_carry_on_where_they_were() {
    let mut g = plain(1, 3);
    assert_eq!(Game::load(&g.save()), Some(g.clone()));
    g.launch(-40.0);
    for i in 0..2000 {
        let (x, _) = ball(&g);
        g.steer(x + 0.3);
        // Whole steps, so there's no part of one to lose.
        g.advance(1.0 / 60.0 + 1e-9);
        if i % 50 == 0 {
            let old = Game::load(&g.save()).expect("a good save");
            assert_eq!((old.bricks(), old.balls(), old.bounces(), old.lowered()), (g.bricks(), g.balls(), g.bounces(), g.lowered()));
            let ((ax, ay), (bx, by)) = (ball(&old), ball(&g));
            assert!((ax - bx).hypot(ay - by) < 0.05);
        }
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut g = plain(2, 6);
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
fn a_new_board_has_a_new_style() {
    let g = Game::new(0, 1);
    for seed in 0..200 {
        assert_ne!(g.another(1, seed).style(), g.style());
    }
    for style in 0..STYLES.len() {
        assert!((0..2000).any(|seed| generate::style_of(seed) == style), "{} never comes up", STYLES[style].name);
    }
    assert_eq!(Game::new(9, 1).level(), 2);
}

/// A board made of just these rows below the top, with the ball sent straight up from the
/// middle. Its bytes go in a save, since no layout is this small.
fn board(level: u8, rows: &[&str], holds: &[(usize, Power)], x: f64) -> Game {
    let mut bricks = [None; CELLS];
    for (r, row) in rows.iter().enumerate() {
        for (c, k) in row.bytes().enumerate() {
            bricks[at(r, c)] = Brick::parse(k);
        }
    }
    for &(cell, power) in holds {
        bricks[cell].as_mut().expect("a brick there").holds = Some(power);
    }
    let still = |b: Option<Brick>| b.filter(|b| b.kind != Kind::Mover);
    let movers: Vec<usize> = (0..CELLS).filter(|&c| bricks[c].is_some_and(|b| b.kind == Kind::Mover)).collect();
    let mut g = plain(level, 0);
    g.launch(0.0);
    let from = g.save();
    let mut save = from[..HEAD].to_vec();
    save[7] = movers.len() as u8;
    save.extend(bricks.map(Brick::pack));
    save.extend(bricks.map(|b| b.is_some() as u8));
    save.extend(bricks.map(|b| Brick::pack(still(b))));
    save.extend(movers.iter().flat_map(|&c| [Brick::pack(bricks[c]), (c / WIDTH) as u8]));
    save.push(0);
    let mut motion: Vec<f64> = from[numbers(&from)..].chunks(8).map(|v| f64::from_le_bytes(v.try_into().unwrap())).collect();
    motion[4] = x;
    let sliding = movers.iter().enumerate().flat_map(|(i, &c)| [(c % WIDTH) as f64, if i % 2 == 0 { 1.0 } else { -1.0 }]);
    motion.splice(4..4, sliding);
    save.extend(motion.iter().flat_map(|v| v.to_le_bytes()));
    Game::load(&save).expect("a good save")
}

/// A cell, by its row below where the top starts.
fn at(row: usize, column: usize) -> usize {
    (HIDDEN + row) * WIDTH + column
}

/// Let time pass until something is hit or caught.
fn until(g: &mut Game, wanted: impl Fn(&Event) -> bool) -> Vec<Event> {
    for _ in 0..240 * 20 {
        let events = g.advance(1.0 / 240.0 + 1e-9);
        if events.iter().any(&wanted) {
            return events;
        }
        assert!(g.flying(), "it ended first");
    }
    panic!("it never happened");
}

#[test]
fn bursts_hit_the_bricks_around_them() {
    let mut g = board(0, &["", "3.......#.", "3112*.....", ".22*#2....", "..1*3....."], &[], 3.5);
    let events = until(&mut g, |e| matches!(e, Event::Hit(..)));
    // The bottom one sets off the one above it, and so on to the last.
    let left = |r: usize, c: usize| g.bricks()[at(r, c)].map(|b| b.hits);
    assert_eq!([left(4, 3), left(3, 3), left(2, 4)], [None; 3]);
    assert_eq!(left(4, 2), None);
    assert_eq!((left(3, 2), left(3, 1)), (None, Some(2)), "hit twice, and out of reach");
    assert_eq!(left(3, 4), Some(1), "solid bricks stay");
    assert_eq!((left(4, 4), left(2, 3), left(3, 5)), (Some(1), None, Some(1)));
    assert_eq!((left(2, 0), left(1, 8)), (Some(3), Some(1)));
    assert!(events.len() >= 8);
}

#[test]
fn says_when_the_paddle_returns_a_ball() {
    let mut g = board(0, &["", "3333333333"], &[], 4.5);
    let (mut falling, mut turns, mut bounces, mut spots) = (false, 0, 0, Vec::new());
    while g.flying() && bounces < 5 {
        let before = ball(&g).1;
        for e in g.advance(1.0 / 240.0 + 1e-9) {
            if let Event::Bounced(spot) = e {
                bounces += 1;
                let side = ball(&g).0 - g.paddle().0;
                assert!(spot as f64 * side >= 0.0 && spot.abs() <= 100, "{spot} when it's {side} from the middle");
                spots.push(spot);
            }
        }
        if !g.flying() {
            break;
        }
        let (x, y) = ball(&g);
        // It can still end up lower in the step when it's returned.
        turns += (falling && y < before && y > LINE) as usize;
        falling = y > before;
        assert!(bounces == turns || bounces == turns + 1, "{bounces} bounces and {turns} turns");
        // Off to one side, then the other.
        g.steer(if bounces % 2 == 0 { x + 0.6 } else { x - 0.6 });
    }
    assert_eq!(bounces, 5);
    assert!(spots.iter().any(|&s| s < -20) && spots.iter().any(|&s| s > 20), "{spots:?}");
}

#[test]
fn solid_bricks_stay_and_dont_count() {
    let mut g = board(0, &["", "....1.....", "...###...."], &[], 4.5);
    let events = until(&mut g, |e| matches!(e, Event::Hit(..)));
    assert!(matches!(events[0], Event::Hit(c, Some(Brick { kind: Kind::Solid, .. })) if c == at(2, 4)));
    assert!(!g.solved());
    let mut g = board(0, &["", "....1.....", "#........#"], &[], 4.5);
    until(&mut g, |e| matches!(e, Event::Hit(_, None)));
    assert!(g.solved() && !g.flying() && g.in_play().len() == 1);
}

/// Shut in with solid bricks on every side but one, a ball still gets out.
#[test]
fn balls_find_a_way_out_of_solid_bricks() {
    let mut worst: f64 = 0.0;
    for rows in [
        ["1#########", "#........#", "#........#", "#........#", "####.#####"],
        ["1.........", "..........", "..........", "..........", "#########."],
        ["1.#.#.#.#.", ".#.#...#.#", "#.#....#..", "..........", ".#########"],
        ["1.........", "###....###", "###....###", "..........", "####.#####"],
    ] {
        for level in LEVELS {
            for start in 0..40 {
                // Already inside, going every which way.
                let mut save = board(level, &rows, &[], 5.0).save();
                let speed = [8.0, 9.5, 11.0][level as usize];
                let angle = (start as f64 * 4.0 - 78.0).clamp(-LIMIT, LIMIT).to_radians();
                for (i, v) in [(4, 5.5), (5, 4.5 * ROW - 1.0), (6, speed * angle.sin()), (7, -speed * angle.cos())] {
                    put(&mut save, i, v);
                }
                let mut g = Game::load(&save).expect("a good save");
                let mut seconds = 0.0;
                while g.flying() && ball(&g).1 < 5.0 * ROW + RADIUS {
                    g.advance(FRAME);
                    seconds += FRAME;
                    if g.bricks()[at(0, 0)].is_none() {
                        break; // It got out through the top instead.
                    }
                    assert!(seconds < 90.0, "{rows:?}, level {level}, start {start}: trapped");
                }
                worst = worst.max(seconds);
            }
        }
    }
    println!("out within {worst:.1} s");
}

#[test]
fn moving_bricks_turn_back_and_can_be_hit() {
    let mut g = board(0, &["", "1..~...2..", "....=....."], &[], 0.5);
    let (mut least, mut most): (f64, f64) = (9.0, 0.0);
    for _ in 0..240 {
        g.advance(1.0 / 60.0);
        g.steer(ball(&g).0);
        let first = g.movers().next().unwrap();
        (least, most) = (least.min(first.2), most.max(first.2));
    }
    assert!((1.0 - 1e-9..1.1).contains(&least) || g.bricks()[at(1, 0)].is_none(), "{least}");
    assert!((5.9..=6.0).contains(&most), "{most}");
    let mut g = board(0, &["", "..........", "....=....."], &[], 5.3);
    let events = until(&mut g, |e| matches!(e, Event::HitMover(..)));
    assert!(matches!(events[0], Event::HitMover(0, Some(Brick { hits: 1, .. }))));
    assert!(!g.solved());
    until(&mut g, |e| {
        matches!(e, Event::HitMover(0, None))
    });
    assert!(g.solved());
}

/// Break the one brick that holds something, and catch it.
fn catch(level: u8, power: Power) -> Game {
    let mut g = board(level, &["", "1111111111", "1111111111", "1111111111"], &[(at(3, 4), power)], 4.5);
    until(&mut g, |e| *e == Event::Hit(at(3, 4), None));
    assert_eq!(g.drops().len(), 1);
    for _ in 0..240 * 10 {
        // Under it, and under the ball too, since that comes down in the same place.
        g.steer(4.5);
        if g.advance(1.0 / 240.0 + 1e-9).contains(&Event::Caught(power)) {
            assert!(g.drops().is_empty() && g.flying());
            return g;
        }
    }
    panic!("never caught");
}

#[test]
fn power_ups_do_what_they_say() {
    for level in LEVELS {
        let fresh = plain(level, 0);
        let g = catch(level, Power::Wide);
        assert!((g.paddle().1 - 1.5 * fresh.paddle().1).abs() < 1e-9);
        assert_eq!(catch(level, Power::Extra).balls(), fresh.balls() + 1);

        let mut g = catch(level, Power::Split);
        assert_eq!(g.in_play().len(), 3);
        // Losing some costs nothing. Losing the last does.
        let balls = g.balls();
        let mut most = 3;
        while g.flying() {
            assert_eq!(g.balls(), balls);
            g.steer(-9.0);
            g.advance(FRAME);
            let now = g.in_play().len();
            assert!(now <= most);
            most = now;
        }
        assert_eq!(g.balls(), balls - 1);
    }
}

#[test]
fn power_ups_wear_off() {
    let mut g = catch(1, Power::Wide);
    let wide = g.paddle().1;
    let mut seconds = 0.0;
    while g.paddle().1 == wide {
        // At the far left, it has to come back in as it narrows.
        let (x, y) = ball(&g);
        g.steer(if y > 9.0 { x } else { -99.0 });
        g.advance(FRAME);
        seconds += FRAME;
        assert!(g.flying() && seconds < 16.0);
    }
    assert!((14.0..15.5).contains(&seconds), "{seconds}");
    let (x, width) = g.paddle();
    assert!(x + width / 2.0 >= RADIUS - 1e-9);
}

/// Each wider paddle adds as much width as the first, for less time. Then they
/// run out one by one.
#[test]
fn wider_paddles_add_up() {
    let step = 1.0 / 240.0 + 1e-9;
    let usual = plain(1, 0).paddle().1;
    // Seconds left before, how much wider the paddle is then and after another,
    // and the seconds left after.
    for (left, before, after, total) in [(0.0, 1.0, 1.5, 15.0), (1.0, 1.5, 2.0, 25.0), (15.0, 1.5, 2.0, 25.0), (16.0, 2.0, 2.5, 30.0), (28.0, 2.5, 2.5, 30.0)] {
        let mut save = about_to_catch(Power::Wide, &[(5.0, 3.0, 0.0)]).save();
        // From there on: the wider paddle, the last bounce, the ball, and the power-up.
        let at = save.len() - 8 * 8;
        save[at..at + 8].copy_from_slice(&f64::to_le_bytes(left));
        let mut g = Game::load(&save).expect("a good save");
        assert!((g.paddle().1 - before * usual).abs() < 1e-9, "{left}");
        while !g.advance(step).contains(&Event::Caught(Power::Wide)) {
            assert!(g.flying());
        }
        assert!((g.paddle().1 - after * usual).abs() < 1e-9, "{left}");
        assert!((total - 0.1..=total).contains(&g.wide()), "{left} became {}", g.wide());
        assert_eq!(Game::load(&g.save()).expect("a good save").wide(), g.wide());
    }

    // Keep one ball up, and time each width.
    let mut save = about_to_catch(Power::Wide, &[(5.0, 3.0, 0.0)]).save();
    let at = save.len() - 8 * 8;
    save[at..at + 8].copy_from_slice(&f64::to_le_bytes(20.0));
    let mut g = Game::load(&save).expect("a good save");
    while !g.advance(step).contains(&Event::Caught(Power::Wide)) {}
    let mut lasted = [0.0; 6];
    while lasted[2] == 0.0 {
        let (x, y) = ball(&g);
        g.steer(if y > 9.0 { x } else { -99.0 });
        g.advance(FRAME);
        assert!(g.flying());
        let (paddle, width) = g.paddle();
        assert!(paddle + width / 2.0 >= RADIUS - 1e-9);
        lasted[(width / usual * 2.0).round() as usize] += FRAME;
    }
    for (width, seconds) in [(5, 5.0), (4, 10.0), (3, 15.0)] {
        assert!((lasted[width] - seconds).abs() < 0.5, "{lasted:?}");
    }
}

/// However many are left, an extra ball is one more, as far as a save can count.
#[test]
fn extra_balls_keep_adding_up() {
    for (left, then) in [(8, 9), (9, 10), (99, 100), (u8::MAX, u8::MAX)] {
        let mut save = about_to_catch(Power::Extra, &[(2.5, 9.0, 0.0)]).save();
        save[3] = left;
        let mut g = Game::load(&save).expect("a good save");
        until(&mut g, |e| *e == Event::Caught(Power::Extra));
        assert_eq!(g.balls(), then);
        assert_eq!(Game::load(&g.save()).map(|g| g.balls()), Some(then));
    }
}

/// A board with this many balls, and a power-up about to be caught.
fn about_to_catch(power: Power, balls: &[(f64, f64, f64)]) -> Game {
    let speed = 9.5;
    let from = board(1, &["", "1111111111"], &[], 4.5).save();
    let mut save = from[..numbers(&from) - 1].to_vec();
    (save[8], save[9]) = (balls.len() as u8, 1);
    save.extend(balls.iter().map(|_| 0));
    save.extend([1, power as u8]);
    save.extend(&from[numbers(&from)..numbers(&from) + 8 * 4]);
    let moving = balls.iter().flat_map(|&(x, y, degrees)| {
        let (sin, cos) = f64::to_radians(degrees).sin_cos();
        [x, y, speed * sin, -speed * cos]
    });
    save.extend(moving.chain([5.0, PADDLE_Y - 0.3]).flat_map(f64::to_le_bytes));
    Game::load(&save).expect("a good save")
}

/// Every ball becomes three, and each three go up different ways.
#[test]
fn three_balls_splits_every_ball() {
    let step = 1.0 / 240.0 + 1e-9;
    // Clear of the bricks, lowest last.
    let high = [(1.0, 3.0, 10.0), (3.0, 4.0, 160.0), (5.0, 5.0, 30.0), (7.0, 6.0, -20.0), (8.0, 7.0, 40.0), (2.0, 8.0, 0.0), (6.0, 8.5, 5.0), (8.5, 8.7, 170.0)];
    for others in 0..=high.len() {
        for degrees in [180.0, 120.0, -112.0, 0.0, 68.0, -68.0, 150.0] {
            let mut balls = high[..others].to_vec();
            balls.push((2.5, 9.0, degrees));
            let mut g = about_to_catch(Power::Split, &balls);
            while !g.advance(step).contains(&Event::Caught(Power::Split)) {}
            let was = g.in_play();
            assert_eq!(was.len(), 3 * balls.len());
            g.advance(step);
            // The ones from the same ball started in the same spot.
            let mut threes: Vec<((f64, f64), Vec<f64>)> = Vec::new();
            for (n, w) in g.in_play().iter().zip(&was) {
                assert!(n.1 < w.1, "{degrees}: one goes down");
                let way = (n.0 - w.0).atan2(w.1 - n.1).to_degrees();
                match threes.iter_mut().find(|t| (t.0 .0 - w.0).hypot(t.0 .1 - w.1) < 0.1) {
                    Some(three) => three.1.push(way),
                    None => threes.push((*w, vec![way])),
                }
            }
            assert_eq!(threes.len(), balls.len());
            for (_, mut ways) in threes {
                ways.sort_by(f64::total_cmp);
                assert!(ways.len() == 3 && ways.windows(2).all(|w| w[1] - w[0] > 20.0), "{degrees}: {ways:?}");
            }
        }
    }
    // Ten are one too many to all become three. The highest goes without.
    let mut many: Vec<_> = high.to_vec();
    many.extend([(2.5, 9.0, 0.0), (4.5, 9.0, 0.0)]);
    let mut g = about_to_catch(Power::Split, &many);
    while !g.advance(step).contains(&Event::Caught(Power::Split)) {}
    let now = g.in_play();
    assert_eq!(now.len(), MOST_BALLS);
    let highest = now.iter().map(|b| b.1).fold(HEIGHT, f64::min);
    assert_eq!(now.iter().filter(|b| b.1 < highest + 0.1).count(), 1);
}

/// Each board cleared makes the balls faster, up to a point. Starting a board over
/// doesn't change that, and a new game goes back to the start.
#[test]
fn balls_speed_up_from_board_to_board() {
    for level in LEVELS {
        let mut g = Game::new(level, 3);
        let first = g.speed();
        let mut before = 0.0;
        for cleared in 0..12 {
            assert!(if cleared <= 8 { g.speed() > before } else { g.speed() == before }, "board {cleared}");
            before = g.speed();
            g.launch(20.0);
            let (x, y) = ball(&g);
            g.advance(0.1);
            let (nx, ny) = ball(&g);
            assert!(((nx - x).hypot(ny - y) / 0.1 - g.speed()).abs() < 1e-6);
            assert_eq!(Game::load(&g.save()).expect("a good save").speed(), g.speed());
            g.restart();
            assert_eq!(g.speed(), before);
            g = g.next(cleared);
        }
        assert!((g.speed() / first - 1.4).abs() < 1e-9);
        assert_eq!(g.another(level, 1).speed(), first);
    }
}

/// Version 5 had the same speed on every board. Its balls take on the new one.
#[test]
fn reads_saves_from_before_balls_sped_up() {
    let mut save = falling(1, 5.0, 4.0, 9.0, 30.0).save();
    (save[0], save[10]) = (5, 4);
    let mut g = Game::load(&save).expect("a good save");
    assert_eq!(g.cleared(), 4);
    let (x, y) = ball(&g);
    g.advance(0.05);
    let (nx, ny) = ball(&g);
    assert!(((nx - x).hypot(ny - y) / 0.05 - g.speed()).abs() < 1e-6 && g.speed() > 9.5);
    save[0] = 6;
    assert!(Game::load(&save).is_none(), "too slow for its board");
}

/// However many balls are in play, the bricks come down about as often as with
/// one.
#[test]
fn more_balls_dont_bring_the_bricks_down_faster() {
    let mut g = about_to_catch(Power::Extra, &[(4.0, 9.0, 180.0), (4.5, 8.0, 180.0), (5.5, 9.5, 180.0), (6.0, 9.3, 180.0)]);
    let mut landed = 0;
    let mut before = g.in_play();
    for _ in 0..90 {
        g.steer(5.0);
        g.advance(1.0 / 240.0 + 1e-9);
        let now = g.in_play();
        landed += now.iter().zip(&before).filter(|(n, b)| n.1 < b.1 && b.1 > 11.0).count();
        before = now;
    }
    assert!(landed > 4, "all of them came back");
    assert_eq!(g.bounces().0, 1);
}

/// With nothing left in view, the hidden rows don't wait for bounces.
#[test]
fn hidden_rows_come_into_view() {
    for level in LEVELS {
        let mut rows = vec![""; ROWS - HIDDEN];
        rows[4] = "....1.....";
        let mut save = board(level, &rows, &[], 4.5).save();
        // The same brick again, in the lowest hidden row and the highest.
        for part in 0..3 {
            for row in [0, HIDDEN - 1] {
                save[HEAD + part * CELLS + row * WIDTH + 2] = 1;
            }
        }
        let mut g = Game::load(&save).expect("a good save");
        until(&mut g, |e| *e == Event::Hit(at(4, 4), None));
        assert!(!g.solved() && g.depth() < 0.1);
        let bottom = if level == 0 { 4 } else { 3 };
        assert_eq!(g.lowered(), bottom + 1, "level {level}");
        for _ in 0..240 {
            g.steer(ball(&g).0 + 0.3);
            g.advance(1.0 / 60.0);
        }
        assert!(g.bricks()[2].is_none() || top_of(&g, 0) >= 0.0 || g.bricks()[(HIDDEN - 1) * WIDTH + 2].is_some());
        let played = Player::new(1, 0.0, 0.0).play(&mut g, 600.0);
        assert!(g.solved(), "level {level}: {} s", played.seconds);
    }
}

/// Bricks that can't be broken don't end the game. They fall apart.
#[test]
fn solid_bricks_dont_end_the_game() {
    let mut save = board(1, &["", "1.........", "", "", "", "", "", "", "....##...."], &[], 1.5).save();
    // One bounce short of going past the line.
    (save[4], save[5]) = (5, (VIEW - 9) as u8);
    put(&mut save, 1, (VIEW - 9) as f64 * ROW);
    let mut g = Game::load(&save).expect("a good save");
    let mut gone = Vec::new();
    while gone.is_empty() {
        g.steer(ball(&g).0 + 0.5);
        gone = g.advance(1.0 / 240.0 + 1e-9).into_iter().filter(|e| matches!(e, Event::Hit(_, None))).collect();
        assert!(g.flying());
    }
    assert_eq!(gone, [Event::Hit(at(8, 4), None), Event::Hit(at(8, 5), None)]);
    assert!(g.flying() && !g.over());
}

/// A ball above the bricks is never pressed against the top as they go back up.
#[test]
fn bricks_wait_to_rise_until_theres_room() {
    let mut held = 0;
    for rows in [["3333333333", ""], ["33.3333.33", "3333333333"], ["3.3..3.333", ""]] {
        for x in 0..20 {
            for degrees in [15.0, 50.0, 70.0, 160.0] {
                let mut save = board(1, &rows, &[], 4.5).save();
                // A row lower than they should be, with a ball in the space above.
                put(&mut save, 1, ROW);
                let (sin, cos) = f64::to_radians(degrees).sin_cos();
                for (i, v) in [(4, 0.3 + x as f64 * 0.49), (5, 0.3), (6, 9.5 * sin), (7, -9.5 * cos)] {
                    put(&mut save, i, v);
                }
                let mut g = Game::load(&save).expect("a good save");
                let mut last = g.depth();
                for _ in 0..240 * 3 {
                    g.advance(1.0 / 240.0 + 1e-9);
                    if !g.flying() {
                        break;
                    }
                    assert!(overlap(&g) < 0.06, "{rows:?}, from {x} at {degrees}: {} in", overlap(&g));
                    held += (g.depth() == last && g.depth() > g.lowered() as f64 * ROW + 0.01) as u32;
                    last = g.depth();
                }
            }
        }
    }
    assert!(held > 100, "only {held} steps");
}

#[test]
fn raising_the_bricks_takes_back_a_row() {
    let mut g = plain(1, 0);
    g.launch(5.0);
    while g.lowered() < 2 {
        g.steer(ball(&g).0 + 0.1);
        g.advance(FRAME);
        assert!(g.flying());
    }
    // They get there smoothly, and a ball on its way through isn't jumped over.
    let mut last = g.depth();
    for _ in 0..60 {
        g.steer(ball(&g).0);
        g.advance(1.0 / 240.0 + 1e-9);
        assert!(g.depth() - last < 0.011);
        last = g.depth();
    }
    let g = catch(1, Power::Raise);
    assert_eq!((g.lowered(), g.bounces().0), (0, 0));
}

#[test]
fn power_ups_are_shared_out_evenly_and_come_back_the_same() {
    for level in LEVELS {
        for seed in 0..60 {
            let mut g = Game::new(level, seed);
            let held = |g: &Game| -> Vec<Power> {
                let movers: Vec<_> = g.movers().map(|m| m.0).collect();
                g.bricks().iter().copied().chain(movers).flatten().filter_map(|b| b.holds).collect()
            };
            let powers = held(&g);
            assert!((4..=12).contains(&powers.len()), "level {level}, seed {seed}: {}", powers.len());
            assert!(level > 0 || !powers.contains(&Power::Raise), "nothing to raise on Easy");
            let most = Power::ALL.map(|p| powers.iter().filter(|&&q| q == p).count()).into_iter().max().unwrap();
            assert!(most <= powers.len().div_ceil(if level > 0 { 4 } else { 3 }));
            let whole = g.clone();
            Player::new(seed, 0.3, 0.1).play(&mut g, 20.0);
            g.restart();
            assert_eq!(g, whole);
        }
    }
}

/// Whatever is in motion, a save carries on just as the game would have.
#[test]
fn saves_keep_everything_in_motion() {
    let mut seen = [false; 5];
    for seed in 0..40 {
        let mut g = Game::new(1 + (seed % 2) as u8, seed);
        let mut player = Player::new(seed, 0.2, 0.0);
        for _ in 0..12 {
            player.play(&mut g, 4.0);
            let old = Game::load(&g.save()).expect("a good save");
            seen[0] |= g.in_play().len() > 1;
            seen[1] |= !g.drops().is_empty();
            seen[2] |= g.wide() > 0.0;
            seen[3] |= g.movers().any(|m| m.0.is_some());
            seen[4] |= g.lowered() > 0 && g.bricks()[..WIDTH].iter().any(|b| b.is_some());
            assert_eq!(old.save(), g.save());
            assert_eq!((old.drops(), old.wide(), old.in_play().len()), (g.drops(), g.wide(), g.in_play().len()));
            // Take the clock's leftovers out of it, then play both on.
            let (mut a, mut b) = (old.clone(), Game::load(&g.save()).unwrap());
            for _ in 0..60 {
                assert_eq!(a.advance(FRAME), b.advance(FRAME));
            }
            assert_eq!(a, b);
        }
    }
    assert_eq!(seen, [true; 5], "the games never covered it all");
}
