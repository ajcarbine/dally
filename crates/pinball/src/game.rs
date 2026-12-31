//! The ball in motion: gravity, bounces, kicks, and the flippers.
//!
//! Lengths are in tenths of the table's width, times in seconds. Down is positive.

use crate::table::{Flipper, Point, Shape, Side, Table, HEIGHT, RADIUS, THICK, WIDTH};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// Seconds. The fastest ball moves a fifth of its own radius in one, so it can't
/// get through anything, and neither can a flipper's end.
const STEP: f64 = 1.0 / 1000.0;
/// Seconds that one call can catch up on.
const CATCH_UP: f64 = 0.25;

/// The table's slope, as how fast a ball speeds up on its way down.
const GRAVITY: f64 = 15.0;
/// The share of its speed that a rolling ball loses in a second.
const DRAG: f64 = 0.06;
const FASTEST: f64 = 46.0;

/// How much of its speed a ball keeps when it bounces. Harder hits keep less.
const WALL: f64 = 0.5;
/// A gate gives a little.
const GATE: f64 = 0.2;
const RUBBER: f64 = 0.72;
const FLIPPER: f64 = 0.62;
const SOFTER: f64 = 0.02;
/// Slower than this, it doesn't bounce at all, so a ball can roll and come to rest.
const SETTLES: f64 = 0.45;
/// How well surfaces grip a ball that hits them.
const GRIP: f64 = 0.2;
/// The most of its speed along a surface that a ball gives up when it starts to
/// roll there. For a solid ball, that's 2/7.
const ROLL: f64 = 2.0 / 7.0;

/// How fast a bumper and a sling send a ball away, and how hard a hit sets off a
/// sling. Any touch sets off a bumper.
const BUMPER_KICK: f64 = 15.0;
const SLING_KICK: f64 = 14.0;
const SLING_NEEDS: f64 = 1.5;
/// How far off a kick can be, in degrees, so a ball never settles into a loop.
const STRAY: f64 = 5.0;

/// How long a flipper is between the middles of its round ends, and their radii.
pub const FLIPPER_LENGTH: f64 = 1.6;
pub const FLIPPER_ENDS: (f64, f64) = (0.28, 0.16);
/// How far its end is below level at rest, and above it when held, in degrees.
pub const FLIPPER_REST: f64 = 28.0;
pub const FLIPPER_HELD: f64 = 27.0;
/// Radians in a second, and how soon it gets there, on the way up and back down.
const FLIP: (f64, f64) = (19.0, 900.0);
const FALL: (f64, f64) = (13.0, 350.0);
/// A straight flipper sends nearly every shot the same way. On its way up, it acts
/// as if it were rounded instead, so where the ball is on it decides where the shot
/// goes. This is where it's level, as a share of its length, and how many degrees
/// it leans from one end to the other.
const CROWN: (f64, f64) = (0.62, 60.0);

/// The slowest and fastest launch.
const LAUNCH: (f64, f64) = (18.0, 34.0);
/// A share of the launch.
const LAUNCH_STRAY: f64 = 0.01;

/// A ball that stays this close to one place for this long, with no flipper held,
/// is stuck. Then it gets a shove.
const STUCK: (f64, f64) = (0.3, 3.0);
const SHOVE: f64 = 13.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// By its number in the table.
    Bumper(usize),
    Sling(usize),
    /// A ball ran into anything else this fast.
    Knock(f64),
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}

/// How far a flipper is above where it rests, in radians, and how fast it's rising.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Swing {
    held: bool,
    angle: f64,
    speed: f64,
}

/// Where something touches the ball: the way out of it, the way it pushes, how far
/// in the ball is, and how fast the surface itself is moving.
struct Contact {
    normal: Point,
    push: Point,
    depth: f64,
    moving: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    seed: u64,
    /// How many times chance has come into it, so a saved game goes on the same way.
    chances: u32,
    ball: Ball,
    /// The ball is on the plunger.
    waiting: bool,
    left: Swing,
    right: Swing,
    /// Where the ball last was when it got anywhere, and how long ago.
    near: Point,
    idle: f64,
    /// Time passed that doesn't fill a step yet.
    owed: f64,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut game = Game {
            seed,
            chances: 0,
            ball: Ball { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0 },
            waiting: true,
            left: Swing::default(),
            right: Swing::default(),
            near: (0.0, 0.0),
            idle: 0.0,
            owed: 0.0,
        };
        game.wait();
        game
    }

    pub fn table(&self) -> &'static Table {
        Table::plain()
    }
    pub fn ball(&self) -> Point {
        (self.ball.x, self.ball.y)
    }
    pub fn velocity(&self) -> Point {
        (self.ball.vx, self.ball.vy)
    }
    /// The ball is on the plunger.
    pub fn waiting(&self) -> bool {
        self.waiting
    }
    /// Nothing is moving, or about to.
    pub fn still(&self) -> bool {
        let settled = |s: &Swing| s.speed == 0.0 && s.angle == if s.held { stroke() } else { 0.0 };
        self.waiting && settled(&self.left) && settled(&self.right)
    }
    /// How far a side's flippers are above where they rest, in degrees.
    pub fn raised(&self, side: Side) -> f64 {
        self.swing(side).angle.to_degrees()
    }
    fn swing(&self, side: Side) -> &Swing {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    /// Hold a side's flippers up, or let them go.
    pub fn flip(&mut self, side: Side, held: bool) {
        match side {
            Side::Left => self.left.held = held,
            Side::Right => self.right.held = held,
        }
    }

    /// Let go of the plunger, pulled back this far, from 0 to 1.
    pub fn launch(&mut self, pull: f64) -> bool {
        if !self.waiting || pull.is_nan() {
            return false;
        }
        let speed = LAUNCH.0 + (LAUNCH.1 - LAUNCH.0) * pull.clamp(0.0, 1.0);
        self.ball.vy = -speed * (1.0 + LAUNCH_STRAY * self.chance());
        self.waiting = false;
        true
    }

    /// Put the ball anywhere, to try something out.
    pub fn place(&mut self, at: Point, velocity: Point) {
        self.ball = Ball { x: at.0, y: at.1, vx: velocity.0, vy: velocity.1 };
        self.waiting = false;
        (self.near, self.idle) = (at, 0.0);
    }

    /// Back on the plunger.
    fn wait(&mut self) {
        let (x, y) = self.table().launch;
        self.place((x, y), (0.0, 0.0));
        self.waiting = true;
    }

    /// Anywhere from -1 to 1.
    fn chance(&mut self) -> f64 {
        self.chances = self.chances.wrapping_add(1);
        let mut rng = Rng::new(self.seed ^ (u64::from(self.chances) << 32));
        rng.below(2001) as f64 / 1000.0 - 1.0
    }

    /// Let this many seconds pass, and say what happened.
    pub fn advance(&mut self, seconds: f64) -> Vec<Event> {
        let mut events = Vec::new();
        if seconds.is_nan() {
            return events;
        }
        self.owed += seconds.clamp(0.0, CATCH_UP);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.left.step();
            self.right.step();
            if !self.waiting {
                self.step(&mut events);
            }
        }
        events
    }

    fn step(&mut self, events: &mut Vec<Event>) {
        let b = &mut self.ball;
        b.vy += GRAVITY * STEP;
        let slowed = 1.0 - DRAG * STEP;
        let speed = b.vx.hypot(b.vy);
        let kept = if speed > FASTEST { FASTEST / speed } else { slowed };
        b.vx *= kept;
        b.vy *= kept;
        b.x += b.vx * STEP;
        b.y += b.vy * STEP;

        let table = self.table();
        for wall in &table.walls {
            if let Some(c) = touch(self.ball(), wall.nearest(self.ball()), THICK) {
                self.bounce(&c, WALL, events);
            }
        }
        for &(a, b) in &table.gates {
            if let Some(c) = self.shut(a, b) {
                self.bounce(&c, GATE, events);
            }
        }
        for (i, sling) in table.slings.iter().enumerate() {
            let [a, b, c] = sling.0;
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let on = Shape::Line(from, to).nearest(self.ball());
                let Some(contact) = touch(self.ball(), on, THICK) else { continue };
                // Its ends are posts, and don't kick.
                let post = on == from || on == to;
                if (from, to) == (a, b) && !post && self.closing(&contact) > SLING_NEEDS {
                    self.kick(&contact, SLING_KICK);
                    events.push(Event::Sling(i));
                } else {
                    self.bounce(&contact, RUBBER, events);
                }
            }
        }
        for (i, bumper) in table.bumpers.iter().enumerate() {
            let hit = touch(self.ball(), bumper.at, bumper.r).filter(|c| self.closing(c) > 0.0);
            if let Some(c) = hit {
                self.kick(&c, BUMPER_KICK);
                events.push(Event::Bumper(i));
            }
        }
        for flipper in &table.flippers {
            if let Some(c) = meet(self.ball(), flipper, self.swing(flipper.side)) {
                self.bounce(&c, FLIPPER, events);
            }
        }

        if self.ball.y > HEIGHT + RADIUS {
            events.push(Event::Lost);
            return self.wait();
        }
        let (x, y) = table.launch;
        if (self.ball.x - x).abs() < 2.0 * RADIUS && self.ball.y >= y && self.ball.vy >= 0.0 {
            return self.wait();
        }
        self.unstick();
    }

    /// How fast the ball is going into something.
    fn closing(&self, c: &Contact) -> f64 {
        (c.moving.0 - self.ball.vx) * c.push.0 + (c.moving.1 - self.ball.vy) * c.push.1
    }

    fn bounce(&mut self, c: &Contact, keeps: f64, events: &mut Vec<Event>) {
        let into = self.closing(c);
        let b = &mut self.ball;
        b.x += c.normal.0 * c.depth;
        b.y += c.normal.1 * c.depth;
        if into <= 0.0 {
            return;
        }
        let (nx, ny) = c.push;
        let push = if into < SETTLES { into } else { into * (1.0 + keeps / (1.0 + SOFTER * into)) };
        b.vx += nx * push;
        b.vy += ny * push;
        if into < SETTLES {
            return;
        }
        let along = (b.vx - c.moving.0) * -ny + (b.vy - c.moving.1) * nx;
        let most = (GRIP * push).min(ROLL * along.abs());
        b.vx += ny * most.copysign(along);
        b.vy -= nx * most.copysign(along);
        events.push(Event::Knock(into));
    }

    /// Send the ball straight away from something, or nearly.
    fn kick(&mut self, c: &Contact, speed: f64) {
        let into = self.closing(c);
        let (sin, cos) = (STRAY * self.chance()).to_radians().sin_cos();
        let (nx, ny) = c.normal;
        let b = &mut self.ball;
        b.x += nx * c.depth;
        b.y += ny * c.depth;
        b.vx += nx * (into + speed);
        b.vy += ny * (into + speed);
        (b.vx, b.vy) = (b.vx * cos - b.vy * sin, b.vx * sin + b.vy * cos);
    }

    /// A gate, where the ball can't go through it.
    fn shut(&self, a: Point, b: Point) -> Option<Contact> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let normal = (dy / length, -dx / length);
        let (x, y) = (self.ball.x - a.0, self.ball.y - a.1);
        let along = (x * dx + y * dy) / length;
        let away = x * normal.0 + y * normal.1;
        let depth = RADIUS + THICK - away;
        let leaving = self.ball.vx * normal.0 + self.ball.vy * normal.1 >= 0.0;
        let clear = away <= 0.0 || depth <= 0.0 || leaving || !(0.0..=length).contains(&along);
        (!clear).then_some(Contact { normal, push: normal, depth, moving: (0.0, 0.0) })
    }

    fn unstick(&mut self) {
        let (x, y) = self.ball();
        if (x - self.near.0).hypot(y - self.near.1) > STUCK.0 || self.left.held || self.right.held {
            (self.near, self.idle) = ((x, y), 0.0);
            return;
        }
        self.idle += STEP;
        if self.idle > STUCK.1 {
            self.idle = 0.0;
            self.ball.vx = SHOVE * 0.5 * self.chance();
            self.ball.vy = -SHOVE;
        }
    }

    /// Compact binary snapshot, everything in motion included.
    pub fn save(&self) -> Vec<u8> {
        let flags = [self.waiting, self.left.held, self.right.held];
        let mut out = vec![SAVE_VERSION, flags.iter().rev().fold(0, |n, &on| n << 1 | u8::from(on))];
        out.extend(self.seed.to_le_bytes());
        out.extend(self.chances.to_le_bytes());
        let b = &self.ball;
        let swings = [self.left, self.right].map(|s| [s.angle, s.speed]);
        let rest = [self.near.0, self.near.1, self.idle, self.owed];
        let numbers = [b.x, b.y, b.vx, b.vy].into_iter().chain(swings.into_iter().flatten()).chain(rest);
        out.extend(numbers.flat_map(f64::to_le_bytes));
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let (head, data) = data.split_first_chunk::<2>()?;
        let (seed, data) = data.split_first_chunk::<8>()?;
        let (chances, data) = data.split_first_chunk::<4>()?;
        let (numbers, []) = data.as_chunks::<8>() else { return None };
        let numbers: Vec<f64> = numbers.iter().map(|&n| f64::from_le_bytes(n)).collect();
        let &[x, y, vx, vy, left, left_speed, right, right_speed, near_x, near_y, idle, owed] = &numbers[..] else { return None };
        let [version, flags] = *head;
        let on = |bit: u8| flags >> bit & 1 == 1;
        let sound = numbers.iter().all(|n| n.is_finite())
            && (0.0..=WIDTH).contains(&x)
            && (0.0..=HEIGHT + 1.0).contains(&y)
            && vx.hypot(vy) <= FASTEST * 2.0
            && [left, right].iter().all(|a| (0.0..=stroke()).contains(a))
            && [left_speed, right_speed].iter().all(|s| (-FALL.0..=FLIP.0).contains(s))
            && (0.0..=STUCK.1 + STEP).contains(&idle)
            && (0.0..=STEP).contains(&owed);
        if version != SAVE_VERSION || flags > 7 || !sound {
            return None;
        }
        let mut game = Game {
            seed: u64::from_le_bytes(*seed),
            chances: u32::from_le_bytes(*chances),
            ball: Ball { x, y, vx, vy },
            waiting: on(0),
            left: Swing { held: on(1), angle: left, speed: left_speed },
            right: Swing { held: on(2), angle: right, speed: right_speed },
            near: (near_x, near_y),
            idle,
            owed,
        };
        // The table may have changed since. A ball that's now inside something starts over.
        if game.waiting || game.buried() > RADIUS / 2.0 {
            game.wait();
        }
        Some(game)
    }

    /// How far the ball is into anything on the table.
    pub fn buried(&self) -> f64 {
        let (table, at) = (self.table(), self.ball());
        let walls = table.walls.iter().map(|w| touch(at, w.nearest(at), THICK));
        let slings = table.slings.iter().flat_map(|s| {
            let [a, b, c] = s.0;
            [(a, b), (b, c), (c, a)].map(|(from, to)| touch(at, Shape::Line(from, to).nearest(at), THICK))
        });
        let bumpers = table.bumpers.iter().map(|b| touch(at, b.at, b.r));
        let flippers = table.flippers.iter().map(|f| meet(at, f, self.swing(f.side)));
        walls.chain(slings).chain(bumpers).chain(flippers).flatten().map(|c| c.depth).fold(0.0, f64::max)
    }
}

/// How far a flipper turns, in radians.
fn stroke() -> f64 {
    (FLIPPER_REST + FLIPPER_HELD).to_radians()
}

impl Swing {
    fn step(&mut self) {
        let (end, target, gain) = if self.held { (stroke(), FLIP.0, FLIP.1) } else { (0.0, -FALL.0, FALL.1) };
        if self.angle == end {
            self.speed = 0.0;
            return;
        }
        let change = target - self.speed;
        self.speed += change.clamp(-gain * STEP, gain * STEP);
        self.angle = (self.angle + self.speed * STEP).clamp(0.0, stroke());
        if self.angle == end {
            self.speed = 0.0;
        }
    }
}

/// The ball against something round, whose middle is at `on`.
fn touch(ball: Point, on: Point, r: f64) -> Option<Contact> {
    let (dx, dy) = (ball.0 - on.0, ball.1 - on.1);
    let away = dx.hypot(dy);
    let depth = RADIUS + r - away;
    if depth <= 0.0 {
        return None;
    }
    // Straight up, in case the ball is exactly in the middle.
    let normal = if away > 1e-9 { (dx / away, dy / away) } else { (0.0, -1.0) };
    Some(Contact { normal, push: normal, depth, moving: (0.0, 0.0) })
}

/// The ball against a flipper: two round ends, and the straight sides between them.
fn meet(ball: Point, flipper: &Flipper, swing: &Swing) -> Option<Contact> {
    // The one on the right is worked out as if it were on the left.
    let way = if flipper.side == Side::Left { 1.0 } else { -1.0 };
    let (x, y) = ((ball.0 - flipper.at.0) * way, ball.1 - flipper.at.1);
    let (big, small) = FLIPPER_ENDS;
    if x.hypot(y) > FLIPPER_LENGTH + big + RADIUS {
        return None;
    }
    let (sin, cos) = (FLIPPER_REST.to_radians() - swing.angle).sin_cos();
    let along = x * cos + y * sin;
    let above = x * sin - y * cos;
    // How much the sides lean, since one end is bigger.
    let lean = (big - small) / FLIPPER_LENGTH;
    let level = (1.0 - lean * lean).sqrt();
    let spot = along * level - above.abs() * lean;
    // Outward along the flipper, and away from its middle.
    let (gap, out, up) = if spot < 0.0 {
        let away = x.hypot(y).max(1e-9);
        (away - big, along / away, above / away)
    } else if spot > level * FLIPPER_LENGTH {
        let away = (along - FLIPPER_LENGTH).hypot(above).max(1e-9);
        (away - small, (along - FLIPPER_LENGTH) / away, above / away)
    } else {
        (above.abs() * level + along * lean - big, lean, level.copysign(above))
    };
    let depth = RADIUS - gap;
    if depth <= 0.0 {
        return None;
    }
    let turned = |out: f64, up: f64| (out * cos + up * sin, out * sin - up * cos);
    let normal = turned(out, up);
    let push = if swing.speed > 0.0 && up > 0.0 {
        let share = (along / FLIPPER_LENGTH).clamp(0.0, 1.0);
        let (s, c) = ((share - CROWN.0) * CROWN.1).to_radians().sin_cos();
        turned(out * c + up * s, up * c - out * s)
    } else {
        normal
    };
    let on = (x - normal.0 * gap, y - normal.1 * gap);
    let moving = (swing.speed * on.1, -swing.speed * on.0);
    let facing = |p: Point| (p.0 * way, p.1);
    Some(Contact { normal: facing(normal), push: facing(push), depth, moving: facing(moving) })
}
