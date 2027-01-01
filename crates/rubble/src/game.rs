//! Playable game state: the balls, the paddle, the power-ups, and the bricks
//! that come down.

use crate::brick::{Brick, Kind, Power};
use crate::generate::{self, Board, DEEPEST};
use crate::paint::Paint;
use dally_rng::Rng;

/// Version 4 was one board at a time, with no points. Version 5's balls were as fast
/// on every board.
const SAVE_VERSION: u8 = 6;

/// Lengths are in bricks' widths. The top is at 0, and down is positive.
pub const WIDTH: usize = 10;
pub const HEIGHT: f64 = 12.7;
/// How tall a row of bricks is.
pub const ROW: f64 = 0.6;
/// Rows of bricks that start out of sight, above the top.
pub const HIDDEN: usize = 4;
/// All the rows a board can fill. They move together, so a brick keeps its cell.
pub const ROWS: usize = HIDDEN + DEEPEST;
pub const CELLS: usize = WIDTH * ROWS;
/// Rows between the top and the line.
pub const VIEW: usize = 16;
/// A brick past this ends the game, unless it can't be broken.
pub const LINE: f64 = VIEW as f64 * ROW;
/// The paddle's upper side.
pub const PADDLE_Y: f64 = 11.7;
/// How thick the paddle is.
pub const PADDLE_H: f64 = 0.34;
/// The furthest from straight up that a ball can be launched, in degrees.
pub const LIMIT: f64 = 70.0;
pub const RADIUS: f64 = 0.22;

/// Seconds. A ball moves much less than its own size in one.
const STEP: f64 = 1.0 / 240.0;
/// Seconds that one call can catch up on.
const CATCH_UP: f64 = 0.25;
/// Where the paddle waits for each launch.
const MIDDLE: f64 = WIDTH as f64 / 2.0;
/// How far from straight up the paddle's ends send a ball, in degrees.
const SPREAD: f64 = 60.0;
/// The least of a ball's speed that goes up or down. It keeps a ball from
/// bouncing between the side walls without ever coming back.
const MIN_RISE: f64 = 0.3;
/// Bounces off solid bricks and the top, with nothing else in between, before a ball is
/// sent on a new path, and how far that can be from straight off the brick.
const PATIENCE: u8 = 4;
/// After this many, the brick gives way. New angles nearly always get a ball out
/// long before. This makes sure of it, whatever the layout.
const GIVES_WAY: u8 = 18;
const MOST_LEAN: f64 = 65.0;

/// How fast the bricks come down, a moving one slides, and a power-up falls. A
/// ball on its way down is always faster than the bricks.
const DOWN_SPEED: f64 = 2.0;
const MOVER_SPEED: f64 = 1.5;
const FALL_SPEED: f64 = 3.2;
/// Half as wide, and half as tall, as a falling power-up.
pub const DROP: (f64, f64) = (0.42, 0.26);

/// How many balls can be in play at once: one, split three times over.
pub const MOST_BALLS: usize = 27;
/// How many can be left, however many are caught.
const MOST_LEFT: u8 = 9;
/// For each hit a brick takes, whatever it came from.
const POINTS: u32 = 10;
/// Each board cleared makes the balls this much faster, as a share of the level's own
/// speed, until this many have been. By then, Easy is about as fast as Hard starts.
const FASTER: f64 = 0.05;
const FASTEST_AFTER: u16 = 8;
/// Degrees between the balls that one splits into.
const SPLIT: f64 = 22.0;
/// Wider paddles add up. Each makes the paddle this much wider, as a share of its
/// usual width, and lasts this many seconds. The last one caught runs out first, and
/// lasts the least.
const WIDER: f64 = 0.5;
pub const WIDE_FOR: [f64; 3] = [15.0, 10.0, 5.0];
/// With several balls in play, only one bounce in this many seconds counts. It's
/// about how long one ball takes to come back, so more balls don't bring the
/// bricks down any faster.
const APART: f64 = 1.5;
/// Where bounces bring the bricks down, they also come down by themselves when
/// none are left below this row. Counted from the top.
const HIGHEST: usize = 3;

struct Level {
    /// How far a ball goes in a second, on the first board.
    speed: f64,
    /// How wide the paddle is.
    paddle: f64,
    balls: u8,
    /// Bounces off the paddle before the bricks come down a row. 0 if they only
    /// come down as the lowest ones are cleared.
    patience: u8,
    /// The most hits a brick can take. Tougher ones on a board take this many.
    tough: u8,
    /// One brick in this many holds a power-up.
    scarcity: usize,
}

const LEVELS: [Level; 3] = [
    Level { speed: 8.0, paddle: 2.4, balls: 5, patience: 0, tough: 2, scarcity: 8 },
    Level { speed: 9.5, paddle: 2.0, balls: 4, patience: 6, tough: 3, scarcity: 9 },
    Level { speed: 11.0, paddle: 1.7, balls: 3, patience: 6, tough: 3, scarcity: 10 },
];

/// By row and then column, hidden rows first.
type Bricks = [Option<Brick>; CELLS];

/// What happened as time passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A ball, or a burst, hit the brick in a cell. This is what's left of it.
    Hit(usize, Option<Brick>),
    /// The same for a moving brick, by its number.
    HitMover(usize, Option<Brick>),
    /// The paddle caught a power-up.
    Caught(Power),
    /// A ball came down on the paddle, and went back up. This is where it hit,
    /// from -100 at the left end to 100 at the right.
    Bounced(i8),
}

/// What a game had when its current board began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    /// Boards cleared before this one.
    cleared: u16,
    balls: u8,
    points: u32,
}

impl Run {
    fn new(level: u8) -> Self {
        Run { cleared: 0, balls: LEVELS[level as usize].balls, points: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    /// Bounces off solid bricks, and the top after them, since it last did
    /// anything else.
    dull: u8,
}

/// A brick that slides along its row, turning back at whatever is in the way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mover {
    /// `None` once it's gone, so the rest keep their numbers.
    brick: Option<Brick>,
    row: u8,
    /// Its left side.
    x: f64,
    /// Which way it's going: 1 or -1.
    way: f64,
}

/// A power-up on its way down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    /// Tells it apart from any others falling.
    pub id: u8,
    pub power: Power,
    pub x: f64,
    pub y: f64,
}

/// Which brick a ball ran into.
#[derive(Clone, Copy)]
enum Target {
    Cell(usize),
    Mover(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    level: u8,
    style: u8,
    run: Run,
    points: u32,
    /// Moving bricks are in here too, where they start.
    start: Bricks,
    /// The color of each of those, as a `Paint`. 0 where there's none.
    paints: [u8; CELLS],
    bricks: Bricks,
    movers: Vec<Mover>,
    /// The middle of the paddle.
    paddle: f64,
    /// Where it's going. It gets there evenly as time passes, so it can't jump
    /// over a ball.
    goal: f64,
    /// The ones in play. Empty while one rests on the paddle.
    flying: Vec<Ball>,
    drops: Vec<Drop>,
    /// Drops so far.
    dropped: u8,
    /// Balls left. However many are in play, they count as one.
    balls: u8,
    /// Off the paddle, since they last brought the bricks down.
    bounces: u8,
    /// Seconds since the last one that counted, up to `APART`.
    since: f64,
    /// Rows the bricks have come down, and how far they have got.
    lowered: u8,
    depth: f64,
    /// Seconds until the paddle is back to its usual width.
    wide: f64,
    /// Time passed that doesn't fill a step yet.
    owed: f64,
}

impl Game {
    /// `level` is 0 to 2, easiest first. The same seed always gives the same board,
    /// though its bricks can take more hits on harder levels.
    pub fn new(level: u8, seed: u64) -> Self {
        Game::with_board(level, &generate::board(seed), Some(seed))
    }

    /// A new board in a different style from this one.
    pub fn another(&self, level: u8, seed: u64) -> Self {
        let mut seeds = (0..).map(|i| seed.wrapping_add(i));
        let seed = seeds.find(|&s| generate::style_of(s) != self.style()).unwrap_or(seed);
        Game::new(level, seed)
    }

    /// The next board, once this one is cleared. Balls and points carry over.
    pub fn next(&self, seed: u64) -> Self {
        let run = Run { cleared: self.run.cleared.saturating_add(1), balls: self.balls, points: self.points };
        let next = self.another(self.level, seed);
        Game { run, balls: run.balls, points: run.points, ..next }
    }

    /// The seed decides which bricks hold power-ups. With `None`, none do.
    pub fn with_board(level: u8, board: &Board, seed: Option<u64>) -> Self {
        let level = level.min(LEVELS.len() as u8 - 1);
        let rules = &LEVELS[level as usize];
        let mut start = board.bricks.map(|b| b.map(|b| Brick { hits: b.hits.min(rules.tough), ..b }));
        if let Some(seed) = seed {
            // Not the numbers that made the board.
            fill(&mut start, rules, &mut Rng::new(seed ^ 0x5275_6262_6c65));
        }
        Game::begin(level, board.style as u8, start, board.paints, Run::new(level))
    }

    fn begin(level: u8, style: u8, start: Bricks, paints: [u8; CELLS], run: Run) -> Self {
        let mut bricks = start;
        let mut movers = Vec::new();
        for (cell, slot) in bricks.iter_mut().enumerate() {
            if slot.is_some_and(|b| b.kind == Kind::Mover) {
                let way = if movers.len() % 2 == 0 { 1.0 } else { -1.0 };
                movers.push(Mover { brick: slot.take(), row: (cell / WIDTH) as u8, x: (cell % WIDTH) as f64, way });
            }
        }
        Game {
            level,
            style,
            run,
            points: run.points,
            start,
            paints,
            bricks,
            movers,
            paddle: MIDDLE,
            goal: MIDDLE,
            flying: Vec::new(),
            drops: Vec::new(),
            dropped: 0,
            balls: run.balls,
            bounces: 0,
            since: APART,
            lowered: 0,
            depth: 0.0,
            wide: 0.0,
            owed: 0.0,
        }
    }

    /// The same board from the start, with the balls and points it began with.
    pub fn restart(&mut self) {
        *self = Game::begin(self.level, self.style, self.start, self.paints, self.run);
    }

    fn rules(&self) -> &'static Level {
        &LEVELS[self.level as usize]
    }
    /// How far a ball goes in a second, on this board.
    pub fn speed(&self) -> f64 {
        self.rules().speed * (1.0 + FASTER * self.run.cleared.min(FASTEST_AFTER) as f64)
    }
    pub fn level(&self) -> u8 {
        self.level
    }
    /// Which of `generate::STYLES` the board is.
    pub fn style(&self) -> usize {
        self.style as usize
    }
    /// The color of the brick that starts in each cell, as a `Paint`, or 0.
    pub fn paints(&self) -> &[u8; CELLS] {
        &self.paints
    }
    /// The same for the moving bricks, in order.
    pub fn mover_paints(&self) -> impl Iterator<Item = u8> {
        let movers = self.start.iter().zip(&self.paints).filter(|(b, _)| b.is_some_and(|b| b.kind == Kind::Mover));
        movers.map(|(_, &p)| p)
    }
    /// The bricks that stay in their cells.
    pub fn bricks(&self) -> &[Option<Brick>; CELLS] {
        &self.bricks
    }
    /// The ones that don't: what's left of each, its row, and its left side.
    pub fn movers(&self) -> impl Iterator<Item = (Option<Brick>, usize, f64)> {
        self.movers.iter().map(|m| (m.brick, m.row as usize, m.x))
    }
    pub fn drops(&self) -> &[Drop] {
        &self.drops
    }
    /// Balls left. However many are in play, they count as one.
    pub fn balls(&self) -> u8 {
        self.balls
    }
    pub fn points(&self) -> u32 {
        self.points
    }
    /// Boards cleared before this one.
    pub fn cleared(&self) -> u16 {
        self.run.cleared
    }
    /// Rows the bricks have come down.
    pub fn lowered(&self) -> usize {
        self.lowered as usize
    }
    /// How far they have come right now, on their way there.
    pub fn depth(&self) -> f64 {
        self.depth
    }
    /// Bounces off the paddle that count toward bringing the bricks down, and how
    /// many it takes. The second is 0 if bounces never do.
    pub fn bounces(&self) -> (u8, u8) {
        (self.bounces, self.rules().patience)
    }
    /// The paddle's middle, and how wide it is.
    pub fn paddle(&self) -> (f64, f64) {
        (self.goal, self.width())
    }
    fn width(&self) -> f64 {
        self.rules().paddle * (1.0 + WIDER * self.widened() as f64)
    }
    /// How many wider paddles have added up right now.
    fn widened(&self) -> usize {
        (0..WIDE_FOR.len()).filter(|&n| self.wide > wide_for(n)).count()
    }
    /// Seconds until the paddle is back to its usual width.
    pub fn wide(&self) -> f64 {
        self.wide
    }
    /// The middle of each ball right now. There's always one, unless the board
    /// is finished: at rest, it's on the paddle.
    pub fn in_play(&self) -> Vec<(f64, f64)> {
        if self.flying.is_empty() {
            return vec![(MIDDLE, PADDLE_Y - RADIUS)];
        }
        self.flying.iter().map(|b| (b.x + b.vx * self.owed, b.y + b.vy * self.owed)).collect()
    }

    /// Only solid bricks are left, if any.
    pub fn solved(&self) -> bool {
        let gone = |b: &Option<Brick>| b.is_none_or(|b| b.kind == Kind::Solid);
        self.bricks.iter().all(gone) && self.movers.iter().all(|m| m.brick.is_none())
    }
    /// The first row that's past the line, or `ROWS`.
    fn past_line(&self) -> usize {
        (HIDDEN + VIEW).saturating_sub(self.lowered()).min(ROWS)
    }
    /// The lowest row with a brick that can be broken.
    fn lowest(&self) -> Option<usize> {
        let still = self.bricks.iter().rposition(|b| b.is_some_and(|b| b.kind != Kind::Solid)).map(|c| c / WIDTH);
        let sliding = self.movers.iter().filter(|m| m.brick.is_some()).map(|m| m.row as usize).max();
        still.max(sliding)
    }
    /// A brick is past the line.
    pub fn crushed(&self) -> bool {
        self.lowest().is_some_and(|row| row >= self.past_line())
    }
    /// Lost: out of balls, or a brick is past the line.
    pub fn over(&self) -> bool {
        self.balls == 0 || self.crushed()
    }
    /// A ball is in motion.
    pub fn flying(&self) -> bool {
        !self.flying.is_empty()
    }
    /// Something has happened that a new board would lose.
    pub fn started(&self) -> bool {
        *self != Game::begin(self.level, self.style, self.start, self.paints, self.run)
    }

    /// Put the middle of the paddle here, or as near as it can go. It can slide
    /// past a wall until only its end is left, so a ball that comes down beside
    /// the wall can land on any part of it. It waits in the middle until a ball
    /// is launched.
    pub fn steer(&mut self, x: f64) {
        let past = self.width() / 2.0 - RADIUS;
        if x.is_finite() && self.flying() {
            self.goal = x.clamp(-past, WIDTH as f64 + past);
        }
    }

    /// Send off a resting ball, this many degrees right of straight up.
    pub fn launch(&mut self, degrees: f64) -> bool {
        if !degrees.is_finite() || self.flying() || self.over() || self.solved() {
            return false;
        }
        self.flying = vec![self.sent(MIDDLE, PADDLE_Y - RADIUS, degrees.clamp(-LIMIT, LIMIT))];
        self.owed = 0.0;
        true
    }

    fn sent(&self, x: f64, y: f64, degrees: f64) -> Ball {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let speed = self.speed();
        Ball { x, y, vx: speed * sin, vy: -speed * cos, dull: 0 }
    }

    /// Let this many seconds pass, and say what happened.
    pub fn advance(&mut self, seconds: f64) -> Vec<Event> {
        let mut events = Vec::new();
        if !self.flying() || seconds.is_nan() {
            return events;
        }
        self.owed += seconds.clamp(0.0, CATCH_UP);
        let steps = (self.owed / STEP) as usize;
        self.owed -= steps as f64 * STEP;
        for left in (1..=steps).rev() {
            let from = self.paddle;
            self.paddle += (self.goal - from) / left as f64;
            self.step(from, &mut events);
            if !self.flying() {
                break;
            }
        }
        events
    }

    /// `from` is where the paddle was a step ago.
    fn step(&mut self, from: f64, events: &mut Vec<Event>) {
        self.move_bricks();
        self.since = (self.since + STEP).min(APART);
        let mut balls = std::mem::take(&mut self.flying);
        let alone = balls.len() == 1;
        for b in &mut balls {
            travel(b);
            self.strike(b, events);
            if self.meets_paddle(b, from) {
                let landed = b.vy > 0.0;
                *b = self.returned(*b, from);
                if landed {
                    let half = self.width() / 2.0 + RADIUS;
                    let spot = ((b.x - self.paddle) / half).clamp(-1.0, 1.0);
                    events.push(Event::Bounced((spot * 100.0).round() as i8));
                }
                if landed && (alone || self.since == APART) {
                    self.bounce();
                }
            }
        }
        balls.retain(|b| b.y - RADIUS <= HEIGHT);
        self.fill_in();
        self.shed(events);
        if self.solved() || self.crushed() {
            self.rest();
        } else if balls.is_empty() {
            self.balls -= 1;
            self.rest();
        } else {
            self.flying = balls;
            self.catch(from, events);
            self.wear_off();
        }
    }

    /// Nothing is in motion any more, and nothing caught carries over.
    fn rest(&mut self) {
        self.flying.clear();
        self.drops.clear();
        (self.paddle, self.goal) = (MIDDLE, MIDDLE);
        (self.wide, self.owed) = (0.0, 0.0);
        self.since = APART;
        self.depth = self.lowered as f64 * ROW;
    }

    /// Bring the bricks down if there aren't any low enough, so the hidden ones
    /// come into view and the last few aren't out of the way. Where bounces never
    /// bring them down, that's as low as they started.
    fn fill_in(&mut self) {
        let started = self.start.iter().rposition(|b| b.is_some_and(|b| b.kind != Kind::Solid)).map_or(0, |c| c / WIDTH);
        let least = if self.rules().patience == 0 { started } else { started.min(HIDDEN + HIGHEST) };
        if let Some(lowest) = self.lowest() {
            self.lowered = self.lowered.max(least.saturating_sub(lowest) as u8);
        }
    }

    /// Bricks that can't be broken fall apart at the line. Nobody could have kept
    /// them from getting there, so they don't end the game.
    fn shed(&mut self, events: &mut Vec<Event>) {
        for cell in self.past_line() * WIDTH..CELLS {
            if self.bricks[cell].take_if(|b| b.kind == Kind::Solid).is_some() {
                events.push(Event::Hit(cell, None));
            }
        }
    }

    /// Whether the bricks can go up this far without pressing a ball that's above
    /// them against the top.
    fn can_rise(&self, by: f64) -> bool {
        let room = 2.0 * RADIUS + 0.02;
        self.flying.iter().all(|b| {
            // The highest that a brick under the ball can be now.
            let least = room + by;
            let under = |row: usize| {
                let y = (row as f64 - HIDDEN as f64) * ROW + self.depth;
                y > b.y && y < least
            };
            let columns = (b.x - RADIUS).max(0.0) as usize..=((b.x + RADIUS) as usize).min(WIDTH - 1);
            let still = (0..ROWS).filter(|&r| under(r)).any(|r| columns.clone().any(|c| self.bricks[r * WIDTH + c].is_some()));
            !still && !self.movers.iter().any(|m| m.brick.is_some() && under(m.row as usize))
        })
    }

    /// All the bricks on their way up or down, and the ones that slide.
    fn move_bricks(&mut self) {
        let gap = self.lowered as f64 * ROW - self.depth;
        if gap > 0.0 || (gap < 0.0 && self.can_rise(-gap)) {
            self.depth += gap.clamp(-DOWN_SPEED * STEP, DOWN_SPEED * STEP);
        }
        for i in 0..self.movers.len() {
            let m = self.movers[i];
            if m.brick.is_none() {
                continue;
            }
            let (mut left, mut right) = (0.0, WIDTH as f64 - 1.0);
            let still = (0..WIDTH).filter(|c| self.bricks[m.row as usize * WIDTH + c].is_some()).map(|c| c as f64);
            let sliding = self.movers.iter().enumerate().filter(|&(j, o)| j != i && o.row == m.row && o.brick.is_some());
            for x in still.chain(sliding.map(|(_, o)| o.x)) {
                if x < m.x {
                    left = f64::max(left, x + 1.0);
                } else {
                    right = f64::min(right, x - 1.0);
                }
            }
            let to = m.x + m.way * MOVER_SPEED * STEP;
            let m = &mut self.movers[i];
            if to < left || to > right {
                m.way = -m.way;
            } else {
                m.x = to;
            }
        }
    }

    /// Bounce off the nearest brick the ball touches, if any.
    fn strike(&mut self, b: &mut Ball, events: &mut Vec<Event>) {
        // As if the first hidden row started at 0.
        let y = b.y - self.depth + HIDDEN as f64 * ROW;
        let reach = |v: f64, size: f64, most: usize| {
            let at = |v: f64| ((v / size).floor().max(0.0) as usize).min(most - 1);
            at(v - RADIUS)..=at(v + RADIUS)
        };
        let cells = reach(y, ROW, ROWS).flat_map(|r| reach(b.x, 1.0, WIDTH).map(move |c| (r, c)));
        let still = cells
            .filter(|&(r, c)| self.bricks[r * WIDTH + c].is_some())
            .map(|(r, c)| (Target::Cell(r * WIDTH + c), c as f64, r));
        let sliding = self.movers.iter().enumerate().filter(|(_, m)| m.brick.is_some());
        let sliding = sliding.map(|(i, m)| (Target::Mover(i), m.x, m.row as usize));
        let mut nearest: Option<(f64, Target, f64, f64)> = None;
        for (target, left, row) in still.chain(sliding) {
            let dx = b.x - b.x.clamp(left, left + 1.0);
            let dy = y - y.clamp(row as f64 * ROW, (row + 1) as f64 * ROW);
            let away = dx.hypot(dy);
            if away < RADIUS && nearest.is_none_or(|n| away < n.0) {
                nearest = Some((away, target, dx, dy));
            }
        }
        // The nearest one is the one it ran into: along a flat row, the seam
        // between two bricks is never nearer than the face of one.
        let Some((away, target, dx, dy)) = nearest else { return };
        let speed = self.speed();
        // Its middle can't get inside a brick in one step, but a save could say so.
        let (nx, ny) = if away > 1e-9 { (dx / away, dy / away) } else { (-b.vx / speed, -b.vy / speed) };
        b.x += nx * (RADIUS - away);
        b.y += ny * (RADIUS - away);
        let into = b.vx * nx + b.vy * ny;
        if into >= 0.0 {
            // A moving brick caught up with it, and only pushes.
            return;
        }
        b.vx -= 2.0 * into * nx;
        b.vy -= 2.0 * into * ny;
        let brick = match target {
            Target::Cell(c) => self.bricks[c],
            Target::Mover(m) => self.movers[m].brick,
        };
        if brick.is_some_and(|k| k.kind == Kind::Solid) {
            b.dull += 1;
            if b.dull >= GIVES_WAY {
                b.dull = 0;
                let weak = brick.map(|k| Brick { kind: Kind::Plain, ..k });
                match target {
                    Target::Cell(c) => self.bricks[c] = weak,
                    Target::Mover(m) => self.movers[m].brick = weak,
                }
            }
            if b.dull > PATIENCE && b.dull.is_multiple_of(3) {
                // Round and round: leave at another angle. Steps of the golden
                // ratio never settle into a loop of their own.
                let lean = (b.dull as f64 * 0.618_034).fract() * MOST_LEAN;
                let (sin, cos) = lean.to_radians().sin_cos();
                let along = speed * sin.copysign(b.vy * nx - b.vx * ny);
                (b.vx, b.vy) = (speed * cos * nx - along * ny, speed * cos * ny + along * nx);
            }
        } else {
            b.dull = 0;
        }
        if b.vy.abs() < MIN_RISE * speed {
            b.vy = (MIN_RISE * speed).copysign(b.vy);
            b.vx = (speed * (1.0 - MIN_RISE * MIN_RISE).sqrt()).copysign(b.vx);
        }
        self.damage(target, events);
    }

    /// Take a hit off a brick. One that bursts takes a hit off those around it.
    fn damage(&mut self, first: Target, events: &mut Vec<Event>) {
        let mut hit = vec![first];
        while let Some(target) = hit.pop() {
            let (slot, row, x) = match target {
                Target::Cell(c) => (&mut self.bricks[c], c / WIDTH, (c % WIDTH) as f64),
                Target::Mover(m) => {
                    let m = &mut self.movers[m];
                    (&mut m.brick, m.row as usize, m.x)
                }
            };
            let Some(brick) = *slot else { continue };
            *slot = brick.hit();
            if brick.kind != Kind::Solid {
                self.points = self.points.saturating_add(POINTS);
            }
            events.push(match target {
                Target::Cell(c) => Event::Hit(c, *slot),
                Target::Mover(m) => Event::HitMover(m, *slot),
            });
            if slot.is_some() {
                continue;
            }
            if let Some(power) = brick.holds {
                self.dropped = self.dropped.wrapping_add(1);
                let y = self.depth + (row as f64 - HIDDEN as f64 + 0.5) * ROW;
                self.drops.push(Drop { id: self.dropped, power, x: x + 0.5, y });
            }
            if brick.kind == Kind::Burst {
                let c = x as usize;
                // Not the ones still out of sight.
                let first = (HIDDEN as f64 - self.depth / ROW).round().max(0.0) as usize;
                for r in row.saturating_sub(1).max(first)..=(row + 1).min(ROWS - 1) {
                    for c in c.saturating_sub(1)..=(c + 1).min(WIDTH - 1) {
                        let near = self.bricks[r * WIDTH + c];
                        hit.extend(near.filter(|b| b.kind != Kind::Solid).map(|_| Target::Cell(r * WIDTH + c)));
                    }
                }
                let near = |m: &Mover| (m.row as usize).abs_diff(row) <= 1 && (m.x - x).abs() < 2.0;
                hit.extend((0..self.movers.len()).filter(|&m| near(&self.movers[m])).map(Target::Mover));
            }
        }
    }

    /// Whether the paddle touches the ball anywhere on its way from `from`. All
    /// of it is solid: its ends and underside as well as its top.
    fn meets_paddle(&self, b: &Ball, from: f64) -> bool {
        let half = self.width() / 2.0;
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
        let half = self.width() / 2.0 + RADIUS;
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

    /// Count a bounce off the paddle.
    fn bounce(&mut self) {
        let patience = self.rules().patience;
        if patience == 0 {
            return;
        }
        self.since = 0.0;
        self.bounces += 1;
        if self.bounces == patience {
            self.bounces = 0;
            self.lowered += 1;
        }
    }

    /// Let the power-ups fall, and use any the paddle touches.
    fn catch(&mut self, from: f64, events: &mut Vec<Event>) {
        let half = self.width() / 2.0 + DROP.0;
        let (left, right) = (from.min(self.paddle) - half, from.max(self.paddle) + half);
        let mut caught = Vec::new();
        self.drops.retain_mut(|d| {
            d.y += FALL_SPEED * STEP;
            let touches = (left..=right).contains(&d.x) && (PADDLE_Y - DROP.1..=PADDLE_Y + PADDLE_H + DROP.1).contains(&d.y);
            if touches {
                caught.push(d.power);
            }
            !touches && d.y - DROP.1 <= HEIGHT
        });
        for power in caught {
            events.push(Event::Caught(power));
            match power {
                Power::Wide => self.wide = wide_for(self.widened() + 1),
                Power::Extra => self.balls = (self.balls + 1).min(MOST_LEFT),
                Power::Split => self.split(),
                Power::Raise => {
                    self.lowered = self.lowered.saturating_sub(1);
                    self.bounces = 0;
                }
            }
        }
    }

    /// Split every ball in three, and send them all up. If there isn't room for that
    /// many, the lowest go first, since they're the closest to being lost.
    fn split(&mut self) {
        self.flying.sort_by(|a, b| b.y.total_cmp(&a.y));
        for i in 0..self.flying.len() {
            let b = &mut self.flying[i];
            b.vy = -b.vy.abs();
            let b = *b;
            let degrees = b.vx.atan2(-b.vy).to_degrees();
            // One on each side, or both on one side if the other is too close to level.
            let turns = if degrees.abs() + SPLIT <= LIMIT { [SPLIT, -SPLIT] } else { [1.0, 2.0].map(|n| -n * SPLIT.copysign(degrees)) };
            for turn in turns.into_iter().take(MOST_BALLS - self.flying.len()) {
                self.flying.push(self.sent(b.x, b.y, degrees + turn));
            }
        }
    }

    fn wear_off(&mut self) {
        let before = self.widened();
        self.wide = (self.wide - STEP).max(0.0);
        if self.widened() < before {
            // A narrower paddle can't go as far past the walls.
            self.steer(self.goal);
        }
    }

    /// Compact binary snapshot, everything in motion included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level, self.style, self.balls, self.bounces, self.lowered, self.dropped];
        out.extend([self.movers.len(), self.flying.len(), self.drops.len()].map(|n| n as u8));
        out.extend(self.run.cleared.to_le_bytes());
        out.push(self.run.balls);
        out.extend([self.run.points, self.points].iter().flat_map(|n| n.to_le_bytes()));
        out.extend(self.start.map(Brick::pack));
        out.extend(self.paints);
        out.extend(self.bricks.map(Brick::pack));
        out.extend(self.movers.iter().flat_map(|m| [Brick::pack(m.brick), m.row]));
        out.extend(self.flying.iter().map(|b| b.dull));
        out.extend(self.drops.iter().flat_map(|d| [d.id, d.power as u8]));
        let mut numbers = vec![self.goal, self.depth, self.wide, self.since];
        numbers.extend(self.movers.iter().flat_map(|m| [m.x, m.way]));
        numbers.extend(self.flying.iter().flat_map(|b| [b.x, b.y, b.vx, b.vy]));
        numbers.extend(self.drops.iter().flat_map(|d| [d.x, d.y]));
        out.extend(numbers.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let [version, level, style, balls, bounces, lowered, dropped, movers, flying, drops] = r.bytes()?;
        let rules = LEVELS.get(level as usize)?;
        if !(4..=SAVE_VERSION).contains(&version)
            || balls > MOST_LEFT
            || (bounces > 0 && bounces >= rules.patience)
            || lowered as usize > HIDDEN + VIEW
            || flying as usize > MOST_BALLS
        {
            return None;
        }
        let (run, points) = if version == 4 {
            (Run::new(level), 0)
        } else {
            let cleared = u16::from_le_bytes(r.bytes()?);
            let [balls] = r.bytes()?;
            let [before, now] = [r.bytes()?, r.bytes()?].map(u32::from_le_bytes);
            (Run { cleared, balls, points: before }, now)
        };
        if !(1..=MOST_LEFT).contains(&run.balls) || points < run.points {
            return None;
        }
        let start = r.bricks()?;
        let paints: [u8; CELLS] = r.bytes()?;
        if start.iter().zip(&paints).any(|(b, &p)| b.is_some() != (1..=Paint::COUNT).contains(&p)) {
            return None;
        }
        let bricks = r.bricks()?;
        let fresh = Game::begin(level, style, start, paints, run);
        // Bricks only ever lose hits.
        let worn = |now: Option<Brick>, was: Option<Brick>| now.is_none_or(|n| was.is_some_and(|w| n.worn_from(w)));
        if fresh.solved() || movers as usize != fresh.movers.len() || !bricks.iter().zip(&fresh.bricks).all(|(&n, &w)| worn(n, w)) {
            return None;
        }
        let mut game = Game { balls, points, bounces, lowered, dropped, bricks, ..fresh };
        for m in &mut game.movers {
            let [brick, row] = r.bytes()?;
            let brick = Brick::unpack(brick)?;
            if !worn(brick, m.brick) || row != m.row {
                return None;
            }
            m.brick = brick;
        }
        let dull: Vec<u8> = (0..flying).map(|_| r.bytes().map(|[d]| d)).collect::<Option<_>>()?;
        let falling: Vec<[u8; 2]> = (0..drops).map(|_| r.bytes()).collect::<Option<_>>()?;

        let across = 0.0..=WIDTH as f64;
        let down = 0.0..=HEIGHT + 1.0;
        let goal = r.number()?;
        game.depth = r.number().filter(|d| (0.0..=(HIDDEN + VIEW) as f64 * ROW).contains(d))?;
        game.wide = r.number().filter(|s| (0.0..=wide_for(WIDE_FOR.len())).contains(s))?;
        game.since = r.number().filter(|s| (0.0..=APART).contains(s))?;
        for m in &mut game.movers {
            m.x = r.number().filter(|x| (0.0..=WIDTH as f64 - 1.0).contains(x))?;
            m.way = r.number().filter(|w| w.abs() == 1.0)?;
        }
        let was = if version < 6 { rules.speed } else { game.speed() };
        // Exactly 1 for a new save, so it comes back the same to the last bit.
        let faster = game.speed() / was;
        for dull in dull {
            let (x, y, vx, vy) = (r.number()?, r.number()?, r.number()?, r.number()?);
            let true_speed = (vx.hypot(vy) / was - 1.0).abs() < 1e-6 && vy.abs() > was * (MIN_RISE - 1e-6);
            if !across.contains(&x) || !down.contains(&y) || !true_speed || dull >= GIVES_WAY {
                return None;
            }
            game.flying.push(Ball { x, y, vx: vx * faster, vy: vy * faster, dull });
        }
        for [id, power] in falling {
            let (x, y) = (r.number()?, r.number()?);
            if !across.contains(&x) || !down.contains(&y) {
                return None;
            }
            game.drops.push(Drop { id, power: Power::from(power)?, x, y });
        }
        if !r.0.is_empty() || (game.flying() && (game.over() || game.solved())) {
            return None;
        }
        if game.flying() {
            game.steer(goal);
            game.paddle = game.goal;
        } else {
            game.rest();
        }
        Some(game)
    }
}

/// Seconds that this many wider paddles last, one after another.
fn wide_for(caught: usize) -> f64 {
    WIDE_FOR.iter().take(caught).sum()
}

/// One step along its way, bouncing off the walls and the top.
fn travel(b: &mut Ball) {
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
    if b.y < RADIUS {
        b.y = 2.0 * RADIUS - b.y;
        b.vy = b.vy.abs();
        if (1..GIVES_WAY - 1).contains(&b.dull) {
            b.dull += 1;
        }
    }
}

/// Put power-ups in some of the bricks, as varied as they can be.
fn fill(bricks: &mut Bricks, rules: &Level, rng: &mut Rng) {
    let holds = |b: &Option<Brick>| b.is_some_and(|b| matches!(b.kind, Kind::Plain | Kind::Mover));
    let mut cells: Vec<usize> = (0..CELLS).filter(|&c| holds(&bricks[c])).collect();
    let powers: Vec<Power> = Power::ALL.into_iter().filter(|&p| p != Power::Raise || rules.patience > 0).collect();
    let mut bag = Vec::new();
    for _ in 0..cells.len().div_ceil(rules.scarcity) {
        if bag.is_empty() {
            bag = powers.clone();
        }
        let power = bag.swap_remove(rng.below(bag.len()));
        let cell = cells.swap_remove(rng.below(cells.len()));
        bricks[cell] = bricks[cell].map(|b| Brick { holds: Some(power), ..b });
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*taken)
    }
    fn number(&mut self) -> Option<f64> {
        self.bytes().map(f64::from_le_bytes).filter(|v| v.is_finite())
    }
    fn bricks(&mut self) -> Option<Bricks> {
        let packed = self.bytes::<CELLS>()?;
        let mut bricks = [None; CELLS];
        for (brick, byte) in bricks.iter_mut().zip(packed) {
            *brick = Brick::unpack(byte)?;
        }
        Some(bricks)
    }
}
