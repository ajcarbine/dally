//! Playable game state: the ball, the paddle, the bricks, and the top that
//! comes down.

use crate::layouts::LAYOUTS;
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// Lengths are in bricks' widths. The top starts at 0, and down is positive.
pub const WIDTH: usize = 10;
pub const HEIGHT: f64 = 12.7;
/// How tall a row of bricks is.
pub const ROW: f64 = 0.6;
/// Rows between the top, before it comes down, and the line.
pub const ROWS: usize = 16;
pub const CELLS: usize = WIDTH * ROWS;
/// A brick past this ends the board.
pub const LINE: f64 = ROWS as f64 * ROW;
/// The paddle's upper side.
pub const PADDLE_Y: f64 = 11.7;
/// How thick the paddle is.
pub const PADDLE_H: f64 = 0.34;
/// The furthest from straight up that a ball can be launched, in degrees.
pub const LIMIT: f64 = 70.0;
pub const RADIUS: f64 = 0.22;

/// Seconds. The ball moves much less than its own size in one.
const STEP: f64 = 1.0 / 240.0;
/// Seconds that one call can catch up on.
const CATCH_UP: f64 = 0.25;
/// Where the paddle waits for each launch.
const MIDDLE: f64 = WIDTH as f64 / 2.0;
/// How far from straight up the paddle's ends send the ball, in degrees.
const SPREAD: f64 = 60.0;
/// The least of the ball's speed that goes up or down. It keeps the ball from
/// bouncing between the side walls without ever coming back.
const MIN_RISE: f64 = 0.3;

struct Level {
    /// How far the ball goes in a second.
    speed: f64,
    /// How wide the paddle is.
    paddle: f64,
    balls: u8,
    /// Bounces off the paddle before the top comes down a row. 0 if it never
    /// does.
    patience: u8,
    /// The most hits a brick can take. Tougher ones in a layout take this many.
    tough: u8,
}

const LEVELS: [Level; 3] = [
    Level { speed: 8.0, paddle: 2.4, balls: 5, patience: 0, tough: 2 },
    Level { speed: 9.5, paddle: 2.0, balls: 4, patience: 6, tough: 3 },
    Level { speed: 11.0, paddle: 1.7, balls: 3, patience: 6, tough: 3 },
];

/// The hits each brick still takes, by row and then column. Rows count from the
/// top, wherever it is.
type Bricks = [u8; CELLS];

/// The ball hit a brick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub cell: usize,
    /// Hits it still takes. At 0 it's gone.
    pub left: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    level: u8,
    layout: u8,
    start: Bricks,
    bricks: Bricks,
    /// The middle of the paddle.
    paddle: f64,
    /// Where it's going. It gets there evenly as time passes, so it can't jump
    /// over the ball.
    goal: f64,
    /// `None` while it rests on the paddle.
    ball: Option<Ball>,
    /// Including the one in play.
    balls: u8,
    /// Off the paddle, since the top last came down.
    bounces: u8,
    /// Rows the top has come down.
    lowered: u8,
    /// Time passed that doesn't fill a step yet.
    owed: f64,
}

impl Game {
    /// `level` is 0 to 2, easiest first.
    pub fn new(level: u8, seed: u64) -> Self {
        Game::with_layout(level, Rng::new(seed).below(LAYOUTS.len()))
    }

    /// A new board with a different layout from this one.
    pub fn another(&self, level: u8, seed: u64) -> Self {
        let step = 1 + Rng::new(seed).below(LAYOUTS.len() - 1);
        Game::with_layout(level, (self.layout as usize + step) % LAYOUTS.len())
    }

    pub fn with_layout(level: u8, layout: usize) -> Self {
        let level = level.min(LEVELS.len() as u8 - 1);
        let layout = layout % LAYOUTS.len();
        let mut start = [0; CELLS];
        for (r, row) in LAYOUTS[layout].iter().enumerate() {
            for (c, k) in row.bytes().enumerate().filter(|&(_, k)| k != b'.') {
                start[r * WIDTH + c] = (k - b'0').min(LEVELS[level as usize].tough);
            }
        }
        Game::begin(level, layout as u8, start)
    }

    fn begin(level: u8, layout: u8, start: Bricks) -> Self {
        Game {
            level,
            layout,
            start,
            bricks: start,
            paddle: MIDDLE,
            goal: MIDDLE,
            ball: None,
            balls: LEVELS[level as usize].balls,
            bounces: 0,
            lowered: 0,
            owed: 0.0,
        }
    }

    /// The same board from the start.
    pub fn restart(&mut self) {
        *self = Game::begin(self.level, self.layout, self.start);
    }

    fn rules(&self) -> &'static Level {
        &LEVELS[self.level as usize]
    }
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn layout(&self) -> usize {
        self.layout as usize
    }
    pub fn bricks(&self) -> &[u8; CELLS] {
        &self.bricks
    }
    /// Balls left, including the one in play.
    pub fn balls(&self) -> u8 {
        self.balls
    }
    /// Rows the top has come down.
    pub fn lowered(&self) -> usize {
        self.lowered as usize
    }
    /// Bounces off the paddle since the top last came down, and how many it
    /// takes. The second is 0 if it never does.
    pub fn bounces(&self) -> (u8, u8) {
        (self.bounces, self.rules().patience)
    }
    /// The paddle's middle, and how wide it is.
    pub fn paddle(&self) -> (f64, f64) {
        (self.goal, self.rules().paddle)
    }
    /// The middle of the ball right now.
    pub fn ball(&self) -> (f64, f64) {
        self.ball.map_or((MIDDLE, PADDLE_Y - RADIUS), |b| (b.x + b.vx * self.owed, b.y + b.vy * self.owed))
    }

    pub fn solved(&self) -> bool {
        self.bricks.iter().all(|&k| k == 0)
    }
    /// A brick is past the line.
    pub fn crushed(&self) -> bool {
        self.bricks[(ROWS - self.lowered()) * WIDTH..].iter().any(|&k| k != 0)
    }
    /// Lost: out of balls, or a brick is past the line.
    pub fn over(&self) -> bool {
        self.balls == 0 || self.crushed()
    }
    /// The ball is in motion.
    pub fn flying(&self) -> bool {
        self.ball.is_some()
    }
    /// Something has happened that a new board would lose.
    pub fn started(&self) -> bool {
        self.flying() || self.bricks != self.start || self.balls != self.rules().balls || self.lowered > 0 || self.bounces > 0
    }

    /// Put the middle of the paddle here, or as near as it can go. It can slide
    /// past a wall until only its end is left, so a ball that comes down beside
    /// the wall can land on any part of it. It waits in the middle until the
    /// ball is launched.
    pub fn steer(&mut self, x: f64) {
        let past = self.rules().paddle / 2.0 - RADIUS;
        if x.is_finite() && self.flying() {
            self.goal = x.clamp(-past, WIDTH as f64 + past);
        }
    }

    /// Send off a resting ball, this many degrees right of straight up.
    pub fn launch(&mut self, degrees: f64) -> bool {
        if !degrees.is_finite() || self.flying() || self.over() || self.solved() {
            return false;
        }
        let (x, y) = self.ball();
        self.ball = Some(self.sent(x, y, degrees.clamp(-LIMIT, LIMIT)));
        self.owed = 0.0;
        true
    }

    fn sent(&self, x: f64, y: f64, degrees: f64) -> Ball {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let speed = self.rules().speed;
        Ball { x, y, vx: speed * sin, vy: -speed * cos }
    }

    /// Let this many seconds pass, and say which bricks were hit.
    pub fn advance(&mut self, seconds: f64) -> Vec<Hit> {
        let mut hits = Vec::new();
        if !self.flying() || seconds.is_nan() {
            return hits;
        }
        self.owed += seconds.clamp(0.0, CATCH_UP);
        let steps = (self.owed / STEP) as usize;
        self.owed -= steps as f64 * STEP;
        for left in (1..=steps).rev() {
            let from = self.paddle;
            self.paddle += (self.goal - from) / left as f64;
            hits.extend(self.step(from));
            if !self.flying() {
                self.owed = 0.0;
                break;
            }
        }
        hits
    }

    /// `from` is where the paddle was a step ago.
    fn step(&mut self, from: f64) -> Option<Hit> {
        let mut b = self.ball?;
        b.x += b.vx * STEP;
        b.y += b.vy * STEP;
        let right = WIDTH as f64 - RADIUS;
        if b.x < RADIUS {
            b.x = 2.0 * RADIUS - b.x;
            b.vx = b.vx.abs();
        } else if b.x > right {
            b.x = 2.0 * right - b.x;
            b.vx = -b.vx.abs();
        }
        let top = self.lowered as f64 * ROW + RADIUS;
        if b.y < top {
            b.y = 2.0 * top - b.y;
            b.vy = b.vy.abs();
        }

        let hit = self.strike(&mut b);
        self.ball = Some(b);
        if self.solved() {
            self.ball = None;
            return hit;
        }

        if self.meets_paddle(&b, from) {
            self.ball = Some(self.returned(b, from));
            if b.vy > 0.0 {
                self.bounce();
            }
        } else if b.y - RADIUS > HEIGHT {
            self.balls -= 1;
            self.ball = None;
            (self.paddle, self.goal) = (MIDDLE, MIDDLE);
        }
        hit
    }

    /// Whether the paddle touches the ball anywhere on its way from `from`. All
    /// of it is solid: its ends and underside as well as its top.
    fn meets_paddle(&self, b: &Ball, from: f64) -> bool {
        let half = self.rules().paddle / 2.0;
        let (left, right) = (from.min(self.paddle) - half, from.max(self.paddle) + half);
        let dx = (b.x - b.x.clamp(left, right)).abs();
        let dy = b.y - PADDLE_Y;
        if b.vy > 0.0 && dy <= 0.0 {
            // Coming down onto the top, a corner of the ball is enough.
            dy + RADIUS > 0.0 && dx <= RADIUS
        } else {
            dx.hypot((-dy).max(dy - PADDLE_H).max(0.0)) < RADIUS - 1e-9
        }
    }

    /// The ball after the paddle touches it. It always goes back up. Where it
    /// lands decides which way, so the paddle can aim. An end that catches it
    /// from the side knocks it away at the widest angle.
    fn returned(&self, b: Ball, from: f64) -> Ball {
        let half = self.rules().paddle / 2.0 + RADIUS;
        let above = PADDLE_Y - RADIUS;
        if b.y <= PADDLE_Y && b.vy < 0.0 {
            // Rising past the paddle's corner, it only slides around it.
            let dx = ((b.x - self.paddle).abs() - half + RADIUS).max(0.0);
            let clear = PADDLE_Y - (RADIUS * RADIUS - dx * dx).max(0.0).sqrt();
            return Ball { y: b.y.min(clear), ..b };
        }
        if b.y <= PADDLE_Y {
            let spot = ((b.x - self.paddle) / half).clamp(-1.0, 1.0);
            return self.sent(b.x, above, spot * SPREAD);
        }
        let side = if b.x < from { -1.0 } else { 1.0 };
        // Already on its way up, it's only carried along.
        let mut next = if b.vy > 0.0 { self.sent(b.x, b.y, side * SPREAD) } else { b };
        next.x = self.paddle + side * half;
        let right = WIDTH as f64 - RADIUS;
        if next.x < RADIUS || next.x > right {
            // No room between the paddle and the wall, so it pops out on top.
            next.x = next.x.clamp(RADIUS, right);
            next.y = above;
        }
        next
    }

    /// Count a bounce off the paddle. The top only ever comes down here, with
    /// the ball below the line, so no brick can land on it.
    fn bounce(&mut self) {
        let patience = self.rules().patience;
        if patience == 0 {
            return;
        }
        self.bounces += 1;
        if self.bounces == patience {
            self.bounces = 0;
            self.lowered += 1;
            if self.crushed() {
                self.ball = None;
            }
        }
    }

    /// Bounce off the nearest brick the ball touches, if any.
    fn strike(&mut self, b: &mut Ball) -> Option<Hit> {
        let y = b.y - self.lowered as f64 * ROW;
        let reach = |v: f64, size: f64, most: usize| {
            let at = |v: f64| ((v / size).floor().max(0.0) as usize).min(most - 1);
            at(v - RADIUS)..=at(v + RADIUS)
        };
        let mut nearest: Option<(f64, usize, f64, f64)> = None;
        for r in reach(y, ROW, ROWS) {
            for c in reach(b.x, 1.0, WIDTH) {
                let cell = r * WIDTH + c;
                if self.bricks[cell] == 0 {
                    continue;
                }
                let dx = b.x - b.x.clamp(c as f64, c as f64 + 1.0);
                let dy = y - y.clamp(r as f64 * ROW, (r + 1) as f64 * ROW);
                let away = dx.hypot(dy);
                if away < RADIUS && nearest.is_none_or(|n| away < n.0) {
                    nearest = Some((away, cell, dx, dy));
                }
            }
        }
        // The nearest one is the one it ran into: along a flat row, the seam
        // between two bricks is never nearer than the face of one.
        let (away, cell, dx, dy) = nearest?;
        let speed = self.rules().speed;
        // Its middle can't get inside a brick in one step, but a save could say so.
        let (nx, ny) = if away > 1e-9 { (dx / away, dy / away) } else { (-b.vx / speed, -b.vy / speed) };
        let into = b.vx * nx + b.vy * ny;
        if into >= 0.0 {
            return None;
        }
        b.x += nx * (RADIUS - away);
        b.y += ny * (RADIUS - away);
        b.vx -= 2.0 * into * nx;
        b.vy -= 2.0 * into * ny;
        if b.vy.abs() < MIN_RISE * speed {
            b.vy = (MIN_RISE * speed).copysign(b.vy);
            b.vx = (speed * (1.0 - MIN_RISE * MIN_RISE).sqrt()).copysign(b.vx);
        }
        self.bricks[cell] -= 1;
        Some(Hit { cell, left: self.bricks[cell] })
    }

    /// Compact binary snapshot, a ball in motion included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level, self.layout, self.balls, self.bounces, self.lowered, self.flying() as u8];
        out.extend(self.start);
        out.extend(self.bricks);
        let b = self.ball.unwrap_or(Ball { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0 });
        [self.goal, b.x, b.y, b.vx, b.vy].iter().for_each(|v| out.extend(v.to_le_bytes()));
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let (&[version, level, layout, balls, bounces, lowered, flying], rest) = data.split_first_chunk::<7>()?;
        let (start, rest) = rest.split_first_chunk::<CELLS>()?;
        let (bricks, rest) = rest.split_first_chunk::<CELLS>()?;
        let rules = LEVELS.get(level as usize)?;
        let known = version == SAVE_VERSION
            && balls <= rules.balls
            && (bounces == 0 || bounces < rules.patience)
            && (lowered == 0 || rules.patience > 0)
            && lowered as usize <= ROWS
            && flying <= 1
            && start.iter().all(|&k| k <= rules.tough)
            && start.iter().any(|&k| k > 0)
            && bricks.iter().zip(start).all(|(k, most)| k <= most);
        if !known || rest.len() != 5 * 8 {
            return None;
        }
        let mut numbers = rest.chunks_exact(8).map(|v| f64::from_le_bytes(v.try_into().unwrap()));
        let mut next = || numbers.next().filter(|v| v.is_finite());
        let (paddle, x, y, vx, vy) = (next()?, next()?, next()?, next()?, next()?);
        let mut game = Game { balls, bounces, lowered, bricks: *bricks, ..Game::begin(level, layout, *start) };
        if flying == 1 {
            let inside = (0.0..=WIDTH as f64).contains(&x) && (0.0..=HEIGHT + 1.0).contains(&y);
            let true_speed = (vx.hypot(vy) / rules.speed - 1.0).abs() < 1e-6 && vy.abs() > rules.speed * (MIN_RISE - 1e-6);
            if !inside || !true_speed || game.over() || game.solved() {
                return None;
            }
            game.ball = Some(Ball { x, y, vx, vy });
            game.steer(paddle);
            game.paddle = game.goal;
        }
        Some(game)
    }
}
