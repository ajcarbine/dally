//! The ball in motion: gravity, bounces, kicks, and the flippers. And what it's all worth.
//!
//! Lengths are in tenths of the table's width, times in seconds. Down is positive.

use crate::table::{less, Flipper, Goal, Machine, Point, Shape, Side, Table, DOOR, HEIGHT, PIECES, PLAIN, RADIUS, THICK, WIDTH};
use dally_rng::Rng;
use std::f64::consts::TAU;

/// Version 1 was one ball on the plain table, with no points.
const SAVE_VERSION: u8 = 2;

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
const ROLLING: f64 = 2.0 / 7.0;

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

/// A gate only pushes a ball out of it this far in a step, for one that stops partway
/// through and turns back.
const GATE_PUSH: f64 = 0.01;

/// How hard a hit has to be to count, for what doesn't kick.
const COUNTS: f64 = 1.5;

/// How far down the bellows blow from, past their mouths, and how far to each side.
const MOUTH: f64 = 0.45;
/// How long they blow, how hard, and the speed they blow a ball up to.
const BLOW: (f64, f64, f64) = (0.5, 320.0, 25.0);

/// Where the water is when the tide is all the way out, which is under the table.
const LOW_WATER: f64 = HEIGHT + 0.5;
/// How much of the tide a bank brings in, and the seconds until all of it has gone out again.
const TIDE_IN: f64 = 0.6;
pub const TIDE_OUT: f64 = 32.0;
/// How fast the water rises to where it's going.
const FLOOD: f64 = 6.0;
/// Under water, the share of its weight that a ball has, and how much of its speed it loses over each unit
/// of length.
const SINKS: f64 = 0.5;
const THICKER: f64 = 0.05;
/// The speed that the water lifts a ball up to.
const LIFT: f64 = 14.0;
/// How fast a ball has to go through the surface to make a splash.
const SPLASH: f64 = 3.0;

/// Half turns a second for each unit of the ball's speed, and the share of it that takes.
const SPIN: (f64, f64) = (0.8, 0.06);
/// The share of its speed that a spinner loses in a second, and what it loses anyway.
const SPIN_DRAG: (f64, f64) = (1.1, 1.0);
const SPIN_FASTEST: f64 = 24.0;

/// Every nudge there's room for, the seconds until one is back, and how hard one is:
/// across, up when it's across, and straight up.
pub const NUDGES: f64 = 2.0;
const NUDGE_BACK: f64 = 8.0;
const NUDGE: (f64, f64, f64) = (4.5, 1.5, 5.0);

/// How close to the middle of a hole a ball falls in, how long it stays, and how long after
/// that the hole lets it go by.
const REACH: f64 = 0.28;
const HOLD: f64 = 0.9;
const LET_GO: f64 = 0.4;

/// How far to each side a ramp's mouth goes, how much a ball slows on the way up, and the speed
/// it settles to after that, and how soon.
const RAMP_SIDE: f64 = 0.45;
const UPHILL: f64 = 20.0;
const CRUISE: (f64, f64) = (11.0, 2.0);
/// Seconds after one ramp in which another is worth more.
const COMBO: f64 = 6.0;
const MOST_COMBO: u32 = 5;

/// Seconds until a bank that's all down comes back up, once the ball is this far away.
const RISE: (f64, f64) = (1.5, 1.0);
/// Seconds until something on a cutting board can be chopped again, so one hit is one chop, and until there's
/// a fresh one once they're all gone.
const CHOPS: f64 = 0.12;
const FRESH: f64 = 4.0;
/// The least speed a ball comes off one with, so it hops along rather than resting there.
const HOP: f64 = 4.0;
/// How many hits it takes to open the geode, how many more each time after that, and the most.
const CRACKS: (u8, u8, u8) = (5, 3, 14);
/// Seconds until it can be cracked again, so one hit is one crack.
const CRACKING: f64 = 0.12;
/// How many balls come out of it, how long until each one, how fast they roll out, and which ways they go,
/// in degrees clockwise from the right.
const INSIDE: usize = 2;
const EMERGE: f64 = 0.35;
const ROLL_OUT: f64 = 7.0;
const WAYS: [f64; INSIDE] = [225.0, 315.0];
/// The most balls that are ever in play.
pub const MOST_IN_PLAY: usize = 1 + INSIDE;
/// How much of its speed a ball keeps when it hits another, and how far apart they're pushed in a step.
const CLACK: f64 = 0.85;
const APART: f64 = 0.02;
/// How many vanes a pinwheel has, and how far out between them a ball rides, as a share of its radius.
pub const VANES: usize = 6;
const RIDES: f64 = 0.64;
/// How soon a ball settles there, for each second.
const SETTLING: f64 = 14.0;
/// How fast a pinwheel turns as it catches a ball and after once around, in radians a second, and how soon it gets
/// up to that. It's quick, because there's nothing to do but wait.
const WHIRL: (f64, f64) = (10.0, 14.0);
const WHIRL_GAIN: f64 = 60.0;
/// The share of its speed that one loses in a second with no ball on it, and what it loses anyway.
const WHIRL_DRAG: (f64, f64) = (0.2, 0.5);
/// Any faster than this, balls roll over it. So there's a while after each ride before the next.
const CATCHES: f64 = 2.0;
/// How fast a ball flies off at first, and after once around.
const FLING: (f64, f64) = (15.0, 21.0);
/// How close a ball rolls over a light in a lane.
const ROLLS: f64 = 0.36;
/// How many times bumpers can go up. Each time, they're worth twice as much.
pub const MOST_LEVEL: u8 = 2;

pub const BALLS: u8 = 3;
/// With the ones that are earned, one for finishing each of this many jobs.
pub const MOST_BALLS: u8 = 5;
pub const JOBS_FOR_BALL: u32 = 3;
/// A ball lost this soon after it's launched comes back, once.
const GRACE: f64 = 8.0;
/// How long everything scores more once every light is lit.
pub const HOT: f64 = 25.0;
/// The most hits it takes to light one. It starts at 1, and goes up each time they're all lit.
const HARDEST: u8 = 3;
/// The most that points are multiplied by.
const MOST: u32 = 5;

/// How fast a ball comes up into a machine: across, the most that varies, and up.
const SHOT_IN: (f64, f64, f64) = (11.5, 1.5, 26.0);
/// How far above where the flippers turn it starts. There's no room for it between them, and they may be up.
const CLEAR: f64 = 1.3;
/// And out of one: across, and down. Then a lost ball comes back for a while.
const DROPS_OUT: (f64, f64) = (2.6, 5.0);
const BACK_OUT: f64 = 4.0;
/// What points are multiplied by in the little machine.
pub const INSIDE_TIMES: u32 = 2;

const BUMPER: u32 = 100;
const SLING: u32 = 10;
const LIGHT: u32 = 500;
/// One that's already lit.
const LIT: u32 = 100;
/// Lighting the last one, for each time they've all been lit.
const ALL_LIT: u32 = 5000;
const DROP: u32 = 300;
const BANK: u32 = 2000;
const CHOP: u32 = 200;
/// The last of one, and the last of them all.
const CHOPPED: u32 = 2000;
const CLEARED: u32 = 5000;
const CRACK: u32 = 300;
const OPENED: u32 = 5000;
/// Each hit while it's open.
const CRYSTAL: u32 = 500;
const RIDE: u32 = 250;
/// For staying on all the way around.
const AROUND: u32 = 500;
const ROLL: u32 = 100;
/// Lighting a whole set of them.
const SET: u32 = 2000;
const CATCH: u32 = 1000;
/// For each ramp in a row.
const RAMP: u32 = 1000;
const STEP_DONE: u32 = 2000;
/// For each job that's been finished.
const JOB_DONE: u32 = 10_000;
const DIVE: u32 = 2500;
/// All the way through both machines.
const LOOP: u32 = 25_000;
const TURN: u32 = 50;
const LANE: u32 = 750;
const BLOWN: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Bumper,
    Sling,
    /// The ball ran into anything that does nothing.
    Knock,
    Light,
    /// A target went down, and it wasn't the last in its bank.
    Drop,
    /// The last one in a bank went down.
    Bank,
    /// A spinner went around half a turn.
    Spin,
    Lane,
    /// The bellows blew a ball back up.
    Blown,
    /// Every light is lit, so everything scores more.
    Hot,
    /// That's over, and the lights are out.
    Cooled,
    /// A ball was lost, but too soon to count.
    Returned,
    Lost,
    /// A light in a lane, or the last one in its set.
    Roll,
    Set,
    /// A hole caught a ball, or threw it out.
    Caught,
    Thrown,
    /// A ball started up a ramp, or got to the top.
    Climb,
    Ramp,
    /// The step of a job that was being worked on is done, or the whole job is.
    Step,
    Job,
    /// Another ball.
    Extra,
    /// A ball went into the water, or came out of it if `which` is 1.
    Splash,
    /// A piece of something on the cutting board was chopped. `which` is the vegetable's number times
    /// `PIECES`, and then the piece's.
    Chop,
    /// That was the last of it, or the last of them all.
    Chopped,
    Cleared,
    /// A hit cracked the geode a little more, or opened it.
    Crack,
    Open,
    /// It's open, and a hit knocked a crystal loose.
    Crystal,
    /// Another ball came out of it.
    Emerge,
    /// One of several balls was lost, and the rest play on.
    Gone,
    /// Two balls ran into each other.
    Clack,
    /// A pinwheel caught a ball, carried it all the way around, or let it go.
    Ride,
    Around,
    Flung,
    /// A ball went into the little machine, or dropped back out of it.
    Dive,
    Surface,
    /// It went into the one in there, and came out where it started.
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub what: What,
    /// By its number in the table.
    pub which: usize,
    /// How fast the ball ran into it.
    pub hard: f64,
    pub points: u32,
    /// Where the ball was.
    pub at: Point,
    /// It happened in the little machine.
    pub inside: bool,
}

/// A ball, and what has hold of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InPlay {
    pub at: Point,
    pub velocity: Point,
    /// The ramp it's on, which is above everything else.
    pub ramp: Option<usize>,
    /// It's in a hole, or on its way out of the geode.
    pub sunk: bool,
    /// The pinwheel it's on.
    pub pinwheel: Option<usize>,
    /// It's in the little machine, and this is only where it went in.
    pub inside: bool,
}

/// What a game has come to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub points: u32,
    /// The ones this ball has made, and the most that any has.
    pub ball: u32,
    pub best_ball: u32,
    /// Things hit since the ball was last on a flipper, and the most there have been.
    pub run: u32,
    pub best_run: u32,
    /// Lights lit, and times they've all been.
    pub lit: u32,
    pub hot: u32,
    /// Jobs finished.
    pub jobs: u32,
}

/// The step of a job that's being worked on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    /// The job's place on the table, and the step's place in it.
    pub job: usize,
    pub step: usize,
    pub goal: Goal,
    /// How many times it takes, and how many are left.
    pub times: u8,
    pub left: u8,
}

/// What has hold of the ball, if it isn't just rolling.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Free,
    /// Which hole, and for how much longer.
    Hole(usize, f64),
    /// Which ramp, how far along it, and how fast.
    Ramp(usize, f64, f64),
    /// Rolling out of the geode: which way, and how far it's got.
    Geode(usize, f64),
    /// Which pinwheel, and how far around it has gone, in radians.
    Pinwheel(usize, f64),
    /// A flipper has just let go of it. Which pinwheel, and how far around it went.
    Flung(usize, f64),
}

/// Bellows are full until they blow, and that takes a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bellows {
    full: bool,
    /// Seconds left of it.
    blowing: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Geode {
    /// How many times this one has been cracked.
    cracks: u8,
    /// How many have been opened.
    opened: u8,
    /// It's open, until there's only one ball left.
    open: bool,
    /// Seconds until it can be cracked again.
    hit: f64,
    /// How many balls are still in it, and seconds until the next comes out.
    inside: u8,
    next: f64,
}

/// How far around a spinner is, in half turns, and how many more it makes in a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spinner {
    turned: f64,
    speed: f64,
}

/// How far around a pinwheel is, in radians, and how fast it's turning. Both are the way it goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Whirl {
    turned: f64,
    speed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    hold: Hold,
    /// Seconds until holes catch it again.
    let_go: f64,
    /// Where it last was when it got anywhere, and how long ago.
    near: Point,
    idle: f64,
}

impl Ball {
    fn new(at: Point, velocity: Point) -> Self {
        Ball { x: at.0, y: at.1, vx: velocity.0, vy: velocity.1, hold: Hold::Free, let_go: 0.0, near: at, idle: 0.0 }
    }
    fn at(&self) -> Point {
        (self.x, self.y)
    }
    fn free(&self) -> bool {
        self.hold == Hold::Free
    }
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
    /// Its place among them all.
    table: usize,
    seed: u64,
    /// How many times chance has come into it, so a saved game goes on the same way.
    chances: u32,
    /// The one that's moving now, and then the rest. They take turns in each step.
    ball: Ball,
    others: Vec<Ball>,
    /// The ball that was moving was lost, and the next has taken its place.
    lost: bool,
    /// The ball is on the plunger.
    waiting: bool,
    left: Swing,
    right: Swing,
    /// Time passed that doesn't fill a step yet.
    owed: f64,
    /// Including the one in play.
    balls: u8,
    tally: Tally,
    /// How many times each light has been hit.
    lights: Vec<u8>,
    bellows: Vec<Bellows>,
    spinners: Vec<Spinner>,
    /// Seconds left of everything scoring more.
    hot: f64,
    /// Ramps in a row, and seconds left for the next.
    combo: u32,
    combo_left: f64,
    /// Which targets are down, and seconds until each bank that's all down comes back up.
    down: Vec<bool>,
    rising: Vec<f64>,
    rolled: Vec<bool>,
    /// Which pieces of each vegetable have been chopped, a bit for each, and seconds until it can be again.
    chopped: Vec<u8>,
    chopping: Vec<f64>,
    /// Seconds until there are fresh ones, once they're all gone.
    fresh: f64,
    geode: Geode,
    pinwheels: Vec<Whirl>,
    /// How many times bumpers have gone up.
    level: u8,
    /// Which step of the job, and how many times it has been done.
    step: u8,
    done: u8,
    /// Seconds left in which a lost ball comes back, and whether this one already has.
    grace: f64,
    returned: bool,
    /// Nudges ready, counting part of the next.
    nudges: f64,
    /// The share of the tide that's in, and where the top of the water is, which catches up with it.
    tide: f64,
    water: f64,
    /// The little machine on this table. Its ball is waiting until this table's goes in.
    small: Option<Box<Game>>,
    /// This is that machine, and its ball has just left: up into the one in here, or down.
    within: bool,
    leaving: Option<Way>,
}

/// How a ball leaves the little machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Up,
    Down,
}

impl Game {
    /// `table` is its place in `Table::all`. One that isn't there gets the first.
    pub fn new(table: usize, seed: u64) -> Self {
        let table = if table < Table::all().len() { table } else { PLAIN };
        Game::at(table, false, seed)
    }
    /// A table, or the little machine on it.
    fn at(table: usize, within: bool, seed: u64) -> Self {
        let on = find(table, within);
        let mut game = Game {
            table,
            seed,
            chances: 0,
            ball: Ball::new((0.0, 0.0), (0.0, 0.0)),
            others: Vec::new(),
            lost: false,
            waiting: true,
            left: Swing::default(),
            right: Swing::default(),
            owed: 0.0,
            balls: BALLS,
            tally: Tally::default(),
            lights: vec![0; on.lights.len()],
            bellows: vec![Bellows { full: true, blowing: 0.0 }; on.bellows.len()],
            spinners: vec![Spinner::default(); on.spinners.len()],
            hot: 0.0,
            combo: 0,
            combo_left: 0.0,
            down: vec![false; on.drops.len()],
            rising: vec![0.0; on.drops.iter().map(|d| d.bank + 1).max().unwrap_or(0)],
            rolled: vec![false; on.rolls.len()],
            chopped: vec![0; on.vegs.len()],
            chopping: vec![0.0; on.vegs.len()],
            fresh: 0.0,
            geode: Geode::default(),
            pinwheels: vec![Whirl::default(); on.pinwheels.len()],
            level: 0,
            step: 0,
            done: 0,
            grace: 0.0,
            returned: false,
            nudges: NUDGES,
            tide: 0.0,
            water: LOW_WATER,
            small: on.small.is_some().then(|| Box::new(Game::at(table, true, !seed))),
            within,
            leaving: None,
        };
        game.wait();
        game
    }

    pub fn table(&self) -> &'static Table {
        find(self.table, self.within)
    }
    /// The little machine on this table, if there is one.
    pub fn small(&self) -> Option<&Game> {
        self.small.as_deref()
    }
    /// The ball is in there.
    pub fn inside(&self) -> bool {
        self.small.as_ref().is_some_and(|s| !s.waiting)
    }
    /// There's a little machine on this table, and its way in is open.
    pub fn open(&self) -> bool {
        self.table().machine.as_ref().is_some_and(|m| self.opens(m))
    }
    /// Its place in `Table::all`.
    pub fn table_number(&self) -> usize {
        self.table
    }
    /// Balls left, counting the one in play.
    pub fn balls(&self) -> u8 {
        self.balls
    }
    pub fn over(&self) -> bool {
        self.balls == 0
    }
    pub fn tally(&self) -> Tally {
        self.tally
    }
    /// What points are multiplied by.
    pub fn times(&self) -> u32 {
        if self.hot > 0.0 { self.tally.hot.saturating_add(1).min(MOST) } else { 1 }
    }
    /// The share that's left of everything scoring more.
    pub fn heat(&self) -> f64 {
        self.hot / HOT
    }
    /// How lit each light is, from 0 to 1.
    pub fn lights(&self) -> impl Iterator<Item = f64> + '_ {
        self.lights.iter().map(|&n| f64::from(n) / f64::from(self.needed()))
    }
    /// How many hits it takes to light one.
    fn needed(&self) -> u8 {
        // Once they're all lit, they stay as they were until that's over.
        let round = self.tally.hot.saturating_add(u32::from(self.hot == 0.0));
        round.min(u32::from(HARDEST)) as u8
    }
    /// Whether each of the bellows is full, and whether it's blowing.
    pub fn bellows(&self) -> impl Iterator<Item = (bool, bool)> + '_ {
        (0..self.bellows.len()).map(|i| (self.full(i), self.bellows[i].blowing > 0.0))
    }
    fn full(&self, i: usize) -> bool {
        let table = self.table();
        if table.tide.is_some() { self.water < table.bellows[i].1 } else { self.bellows[i].full }
    }
    /// Where the top of the water is. It's past the bottom of the table when the tide is out.
    pub fn water(&self) -> f64 {
        self.water
    }
    /// There's no water in the lane that a ball is launched up.
    fn under(&self, (x, y): Point) -> bool {
        y > self.water && x < self.table().launch.0 - 2.0 * RADIUS
    }
    /// How far around each spinner is, in half turns.
    pub fn spinners(&self) -> impl Iterator<Item = f64> + '_ {
        self.spinners.iter().map(|s| s.turned)
    }
    /// Which targets are down.
    pub fn down(&self) -> &[bool] {
        &self.down
    }
    /// Which pieces of each vegetable are on the cutting board, a bit for each.
    pub fn pieces(&self) -> impl Iterator<Item = u8> + '_ {
        self.chopped.iter().map(|&cut| (0..PIECES).filter(|&i| on_board(cut, i)).fold(0, |all, i| all | 1 << i))
    }
    /// Which of the lights in lanes are lit.
    pub fn rolled(&self) -> &[bool] {
        &self.rolled
    }
    /// How many times bumpers have gone up, to `MOST_LEVEL`.
    pub fn level(&self) -> u8 {
        self.level
    }
    /// How far the geode is from whole to open, from 0 to 1. It's 1 until there's only one ball left.
    pub fn cracked(&self) -> f64 {
        if self.geode.open { 1.0 } else { f64::from(self.geode.cracks) / f64::from(self.cracks_needed()) }
    }
    /// How many geodes have been opened.
    pub fn opened(&self) -> u8 {
        self.geode.opened
    }
    fn cracks_needed(&self) -> u8 {
        let (first, more, most) = CRACKS;
        first.saturating_add(more.saturating_mul(self.geode.opened)).min(most)
    }
    /// How far around each pinwheel is, in degrees clockwise.
    pub fn pinwheels(&self) -> impl Iterator<Item = f64> + '_ {
        self.pinwheels.iter().zip(&self.table().pinwheels).map(|(w, p)| (w.turned * p.way).to_degrees())
    }
    /// This one is slow enough to catch a ball.
    pub fn catches(&self, i: usize) -> bool {
        self.pinwheels[i].speed < CATCHES
    }
    /// Every ball in play.
    pub fn in_play(&self) -> impl Iterator<Item = InPlay> + '_ {
        [&self.ball].into_iter().chain(&self.others).map(|b| InPlay {
            at: b.at(),
            velocity: (b.vx, b.vy),
            ramp: if let Hold::Ramp(i, ..) = b.hold { Some(i) } else { None },
            sunk: matches!(b.hold, Hold::Hole(..) | Hold::Geode(..)),
            pinwheel: if let Hold::Pinwheel(i, _) | Hold::Flung(i, _) = b.hold { Some(i) } else { None },
            inside: self.inside(),
        })
    }
    /// The ramp that the ball is on, which is above everything else.
    pub fn on_ramp(&self) -> Option<usize> {
        if let Hold::Ramp(i, ..) = self.ball.hold { Some(i) } else { None }
    }
    /// The hole that has the ball.
    pub fn in_hole(&self) -> Option<usize> {
        if let Hold::Hole(i, _) = self.ball.hold { Some(i) } else { None }
    }
    /// What to do next, if the table has jobs.
    pub fn task(&self) -> Option<Task> {
        let jobs = &self.table().jobs;
        if jobs.is_empty() {
            return None;
        }
        let job = self.tally.jobs as usize % jobs.len();
        let step = usize::from(self.step);
        let &(goal, times) = jobs[job].get(step)?;
        // Each time through all of them, there's more hammering.
        let rounds = (self.tally.jobs as usize / jobs.len()).min(9) as u8;
        let times = if goal == Goal::Bumper { times.saturating_mul(rounds + 1) } else { times };
        Some(Task { job, step, goal, times, left: times.saturating_sub(self.done) })
    }
    /// A ball lost now would come back.
    pub fn grace(&self) -> bool {
        self.grace > 0.0
    }
    /// Nudges ready, counting part of the next.
    pub fn nudges(&self) -> f64 {
        self.nudges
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
        self.waiting && self.spinners.iter().all(|s| s.speed == 0.0) && self.pinwheels.iter().all(|w| w.speed == 0.0) && settled(&self.left) && settled(&self.right)
            && self.small.as_ref().is_none_or(|s| s.still())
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

    /// Hold a side's flippers up, or let them go, and the little machine's too. As one goes up, a pinwheel lets go of its ball.
    pub fn flip(&mut self, side: Side, held: bool) {
        if held && !self.swing(side).held {
            self.shift(side);
            for ball in [&mut self.ball].into_iter().chain(&mut self.others) {
                if let Hold::Pinwheel(i, far) = ball.hold {
                    ball.hold = Hold::Flung(i, far);
                }
            }
        }
        if let Some(small) = &mut self.small {
            small.flip(side, held);
        }
        match side {
            Side::Left => self.left.held = held,
            Side::Right => self.right.held = held,
        }
    }

    /// The lights in lanes move over by one, so the ball can go through one that isn't lit.
    fn shift(&mut self, side: Side) {
        let rolls = &self.table().rolls;
        for set in 0..=rolls.iter().map(|r| r.set).max().unwrap_or(0) {
            let mut lanes: Vec<usize> = (0..rolls.len()).filter(|&i| rolls[i].set == set).collect();
            if lanes.is_empty() {
                continue;
            }
            lanes.sort_by(|&a, &b| rolls[a].at.0.total_cmp(&rolls[b].at.0));
            let mut lit: Vec<bool> = lanes.iter().map(|&i| self.rolled[i]).collect();
            match side {
                Side::Left => lit.rotate_left(1),
                Side::Right => lit.rotate_right(1),
            }
            lanes.into_iter().zip(lit).for_each(|(i, on)| self.rolled[i] = on);
        }
    }

    /// Let go of the plunger, pulled back this far, from 0 to 1.
    pub fn launch(&mut self, pull: f64) -> bool {
        if !self.waiting || self.over() || pull.is_nan() {
            return false;
        }
        let speed = LAUNCH.0 + (LAUNCH.1 - LAUNCH.0) * pull.clamp(0.0, 1.0);
        self.ball.vy = -speed * (1.0 + LAUNCH_STRAY * self.chance());
        self.waiting = false;
        self.grace = if self.returned { 0.0 } else { GRACE };
        true
    }

    /// Push the table, and the ball with it: across if `way` is -1 or 1, and up if it's 0.
    pub fn nudge(&mut self, way: i8) -> bool {
        if let Some(small) = self.small.as_mut().filter(|s| !s.waiting) {
            return small.nudge(way);
        }
        if self.waiting || self.nudges < 1.0 || !self.free().any(|_| true) {
            return false;
        }
        self.nudges -= 1.0;
        let (across, lift, up) = NUDGE;
        for ball in [&mut self.ball].into_iter().chain(&mut self.others).filter(|b| b.free()) {
            ball.vx += across * f64::from(way.signum());
            ball.vy -= if way == 0 { up } else { lift };
        }
        true
    }
    /// Every ball that's rolling on the table, with nothing holding it.
    fn free(&self) -> impl Iterator<Item = &Ball> + '_ {
        [&self.ball].into_iter().chain(&self.others).filter(|b| b.free())
    }

    /// Put the ball anywhere, to try something out.
    pub fn place(&mut self, at: Point, velocity: Point) {
        self.ball = Ball::new(at, velocity);
        self.waiting = false;
        if let Some(small) = self.small.as_mut().filter(|s| !s.waiting) {
            small.wait();
        }
    }

    /// The same, in the little machine, if there is one.
    pub fn place_inside(&mut self, at: Point, velocity: Point) {
        if let Some(small) = &mut self.small {
            small.place(at, velocity);
            self.waiting = false;
        }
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
            self.tick(&mut events);
        }
        events
    }

    /// One step.
    fn tick(&mut self, events: &mut Vec<Event>) {
        self.left.step();
        self.right.step();
        for i in 0..self.spinners.len() {
            self.turn(i, events);
        }
        self.whirl();
        if self.small.is_some() && self.tick_small(events) {
            return;
        }
        if !self.waiting {
            self.pass(events);
            self.collide(events);
            for _ in 0..=self.others.len() {
                self.ball.let_go = (self.ball.let_go - STEP).max(0.0);
                match self.ball.hold {
                    Hold::Free => self.step(events),
                    Hold::Hole(i, left) => self.stay(i, left - STEP, events),
                    Hold::Ramp(i, far, speed) => self.ride(i, far, speed, events),
                    Hold::Geode(i, far) => self.emerge(i, far + ROLL_OUT * STEP),
                    Hold::Pinwheel(i, far) => self.around(i, far, events),
                    Hold::Flung(i, far) => self.fling(i, far, events),
                }
                // One that's lost has already given its turn to the next.
                if self.lost {
                    self.lost = false;
                } else {
                    self.others.push(self.ball);
                    self.ball = self.others.remove(0);
                }
            }
        }
    }

    /// One step of the little machine, where only the flippers move until a ball is in it. Everything out here
    /// waits while one is, and this says so.
    fn tick_small(&mut self, events: &mut Vec<Event>) -> bool {
        let Some(mut small) = self.small.take() else { return false };
        let playing = !small.waiting;
        // It's all one run, in there and out here.
        (small.tally.run, small.tally.best_run) = (self.tally.run, self.tally.best_run);
        let mut made = Vec::new();
        small.tick(&mut made);
        if playing {
            (self.tally.run, self.tally.best_run) = (small.tally.run, small.tally.best_run);
        }
        let way = small.leaving.take();
        self.small = Some(small);
        for event in made {
            let points = self.earn(event.points * INSIDE_TIMES);
            events.push(Event { points, inside: true, ..event });
        }
        if let Some(way) = way {
            self.come_out(way, events);
        }
        playing
    }

    /// Every target in front of a machine is down, so there's a way in.
    fn opens(&self, machine: &Machine) -> bool {
        self.table().drops.iter().zip(&self.down).all(|(d, &down)| down || d.bank != machine.bank)
    }

    /// Into the little machine, or out of this one into the one that's in it.
    fn go_in(&mut self, machine: Machine, hard: f64, events: &mut Vec<Event>) {
        // The targets in front are back once the ball is out of their way.
        self.rising[machine.bank] = STEP;
        let side = self.ball.vx;
        self.ball = Ball::new((machine.door, machine.bottom()), (0.0, 0.0));
        if self.within {
            self.leaving = Some(Way::Up);
            return self.wait();
        }
        self.score(What::Dive, 0, hard, DIVE, events);
        self.work(Goal::Dive, hard, events);
        if let Some(small) = &mut self.small {
            small.nudges = NUDGES;
            small.shoot_in(side);
        }
    }
    /// A ball comes up from the flippers, toward whichever side it was already going.
    fn shoot_in(&mut self, side: f64) {
        let flippers = &self.table().flippers;
        let share = 1.0 / flippers.len() as f64;
        let (x, y) = flippers.iter().fold((0.0, -CLEAR), |(x, y), f| (x + f.at.0 * share, y + f.at.1 * share));
        let (across, varies, up) = SHOT_IN;
        let across = (across + varies * self.chance()).copysign(side);
        self.place((x, y), (across, -up));
    }

    fn come_out(&mut self, way: Way, events: &mut Vec<Event>) {
        let Some(machine) = self.table().machine else { return };
        let side = self.chance();
        let hard = match way {
            Way::Up => {
                self.grace = GRACE;
                self.shoot_in(side);
                self.score(What::Loop, 0, SHOT_IN.2, LOOP, events);
                return;
            }
            Way::Down => DROPS_OUT.1,
        };
        self.grace = self.grace.max(BACK_OUT);
        self.place((machine.door, machine.bottom() + 1.2 * RADIUS), (DROPS_OUT.0.copysign(side), hard));
        events.push(Event { what: What::Surface, which: 0, hard, points: 0, at: self.ball(), inside: false });
    }

    /// Balls that are in each other's way.
    fn collide(&mut self, events: &mut Vec<Event>) {
        if self.others.is_empty() {
            return;
        }
        let table = self.table();
        // On a ramp, only one that's just about on the table can touch what's there.
        let low = |hold| match hold {
            Hold::Ramp(i, far, _) => far < 2.0 * RADIUS || far > table.ramps[i].length() - 2.0 * RADIUS,
            _ => true,
        };
        let mut all: Vec<Ball> = [self.ball].into_iter().chain(self.others.iter().copied()).collect();
        for i in 1..all.len() {
            let (before, after) = all.split_at_mut(i);
            for a in before {
                let b = &mut after[0];
                let hard = match (a.hold, b.hold) {
                    (Hold::Free, held) | (held, Hold::Free) if low(held) => clack(a, b),
                    (Hold::Ramp(i, af, av), Hold::Ramp(j, bf, bv)) if i == j => {
                        // In a line, so they only trade speeds.
                        let (gap, closing) = if af < bf { (bf - af, av - bv) } else { (af - bf, bv - av) };
                        if gap < 2.0 * RADIUS && closing > 0.0 {
                            (a.hold, b.hold) = (Hold::Ramp(i, af, bv), Hold::Ramp(j, bf, av));
                            closing
                        } else {
                            0.0
                        }
                    }
                    _ => 0.0,
                };
                if hard > SETTLES {
                    events.push(Event { what: What::Clack, which: 0, hard, points: 0, at: a.at(), inside: false });
                }
            }
        }
        self.ball = all.remove(0);
        self.others = all;
    }

    /// What only runs down while the ball is in play.
    fn pass(&mut self, events: &mut Vec<Event>) {
        self.grace = (self.grace - STEP).max(0.0);
        self.nudges = (self.nudges + STEP / NUDGE_BACK).min(NUDGES);
        self.combo_left = (self.combo_left - STEP).max(0.0);
        for b in &mut self.bellows {
            b.blowing = (b.blowing - STEP).max(0.0);
        }
        self.rise();
        self.restock();
        self.hatch(events);
        if let Some(high) = self.table().tide {
            self.tide = (self.tide - STEP / TIDE_OUT).max(0.0);
            let to = LOW_WATER + (high - LOW_WATER) * self.tide;
            self.water = (self.water - FLOOD * STEP).max(to);
        }
        if self.hot > 0.0 {
            self.hot = (self.hot - STEP).max(0.0);
            if self.hot == 0.0 {
                self.lights.fill(0);
                events.push(Event { what: What::Cooled, which: 0, hard: 0.0, points: 0, at: self.ball(), inside: false });
            }
        }
    }

    /// Points for the ball in play. Returns what they come to.
    fn earn(&mut self, points: u32) -> u32 {
        let points = points * self.times();
        let t = &mut self.tally;
        t.points = t.points.saturating_add(points);
        t.ball = t.ball.saturating_add(points);
        t.best_ball = t.best_ball.max(t.ball);
        points
    }

    /// Whatever scores goes through here.
    fn score(&mut self, what: What, which: usize, hard: f64, points: u32, events: &mut Vec<Event>) {
        let points = self.earn(points);
        let t = &mut self.tally;
        // One pass through a spinner isn't a run.
        if !matches!(what, What::Spin | What::Hot | What::Set | What::Step | What::Job | What::Chopped | What::Cleared | What::Open) {
            t.run = t.run.saturating_add(1);
            t.best_run = t.best_run.max(t.run);
        }
        events.push(Event { what, which, hard, points, at: self.ball(), inside: false });
    }

    /// Something was done that a job might be waiting for.
    fn work(&mut self, goal: Goal, hard: f64, events: &mut Vec<Event>) {
        let Some(task) = self.task().filter(|t| t.goal == goal) else { return };
        self.done += 1;
        if task.left > 1 {
            return;
        }
        self.done = 0;
        self.step += 1;
        if usize::from(self.step) < self.table().jobs[task.job].len() {
            return self.score(What::Step, task.step, hard, STEP_DONE, events);
        }
        self.step = 0;
        self.tally.jobs = self.tally.jobs.saturating_add(1);
        self.score(What::Job, task.job, hard, JOB_DONE.saturating_mul(self.tally.jobs.min(20)), events);
        if self.tally.jobs.is_multiple_of(JOBS_FOR_BALL) && self.balls < MOST_BALLS {
            self.balls += 1;
            events.push(Event { what: What::Extra, which: 0, hard: 0.0, points: 0, at: self.ball(), inside: false });
        }
    }

    /// Banks that are all down come back up, but never into the ball.
    fn rise(&mut self) {
        let drops = &self.table().drops;
        for bank in 0..self.rising.len() {
            if self.rising[bank] == 0.0 {
                continue;
            }
            self.rising[bank] = (self.rising[bank] - STEP).max(STEP);
            let close = |line: (Point, Point)| {
                let on = |b: &Ball| Shape::Line(line.0, line.1).nearest(b.at());
                self.free().any(|b| (b.x - on(b).0).hypot(b.y - on(b).1) < RISE.1)
            };
            let mut all = drops.iter().filter(|d| d.bank == bank);
            if self.rising[bank] > STEP || all.any(|d| close(d.line)) {
                continue;
            }
            self.rising[bank] = 0.0;
            for (down, _) in self.down.iter_mut().zip(drops).filter(|(_, d)| d.bank == bank) {
                *down = false;
            }
        }
    }

    fn knock_down(&mut self, i: usize, hard: f64, events: &mut Vec<Event>) {
        let drops = &self.table().drops;
        let bank = drops[i].bank;
        self.down[i] = true;
        if self.down.iter().zip(drops).any(|(&down, d)| d.bank == bank && !down) {
            return self.score(What::Drop, i, hard, DROP, events);
        }
        // The ones in front of a machine wait for a ball to go in.
        self.rising[bank] = if self.table().machine.is_some_and(|m| m.bank == bank) { 0.0 } else { RISE.0 };
        if let Some(b) = self.bellows.get_mut(bank) {
            b.full = true;
        }
        if self.table().tide.is_some() {
            self.tide = (self.tide + TIDE_IN).min(1.0);
        }
        self.score(What::Bank, i, hard, BANK, events);
        self.work(Goal::Bank, hard, events);
    }

    /// Fresh vegetables once they've all been chopped, but never under the ball.
    fn restock(&mut self) {
        for left in &mut self.chopping {
            *left = (*left - STEP).max(0.0);
        }
        if self.fresh == 0.0 {
            return;
        }
        self.fresh = (self.fresh - STEP).max(STEP);
        let close = |b: &Ball, on: Point, r: f64| (b.x - on.0).hypot(b.y - on.1) < RISE.1 + r;
        let under = self.free().any(|b| self.table().vegs.iter().any(|v| close(b, v.line(0).nearest(b.at()), v.r)));
        if self.fresh == STEP && !under {
            self.fresh = 0.0;
            self.chopped.fill(0);
        }
    }

    fn chop(&mut self, veg: usize, piece: usize, hard: f64, events: &mut Vec<Event>) {
        self.chopped[veg] |= 1 << piece;
        self.chopping[veg] = CHOPS;
        self.score(What::Chop, veg * PIECES + piece, hard, CHOP, events);
        if self.chopped[veg] == ALL_CHOPPED {
            self.score(What::Chopped, veg, hard, CHOPPED, events);
            let banks = self.rising.len();
            self.bellows.iter_mut().skip(banks).for_each(|b| b.full = true);
            if self.chopped.iter().all(|&cut| cut == ALL_CHOPPED) {
                self.score(What::Cleared, 0, hard, CLEARED, events);
                self.bellows.iter_mut().for_each(|b| b.full = true);
                self.fresh = FRESH;
            }
        }
        self.work(Goal::Chop, hard, events);
    }

    /// Balls come out of an open geode one at a time. Once there's only one left in play, there's a fresh geode.
    fn hatch(&mut self, events: &mut Vec<Event>) {
        self.geode.hit = (self.geode.hit - STEP).max(0.0);
        if !self.geode.open {
            return;
        }
        self.geode.next = (self.geode.next - STEP).max(0.0);
        if self.geode.inside > 0 && self.geode.next == 0.0 {
            let ball = self.hatched();
            self.others.push(ball);
            events.push(Event { what: What::Emerge, which: self.geode.inside.into(), hard: 0.0, points: 0, at: ball.at(), inside: false });
        } else if self.geode.inside == 0 && self.others.is_empty() {
            (self.geode.open, self.geode.cracks, self.geode.next) = (false, 0, 0.0);
        }
    }
    /// The next ball in the geode.
    fn hatched(&mut self) -> Ball {
        self.geode.inside -= 1;
        self.geode.next = EMERGE;
        let at = self.table().geode.map_or((0.0, 0.0), |g| g.at);
        Ball { hold: Hold::Geode(self.geode.inside.into(), 0.0), ..Ball::new(at, (0.0, 0.0)) }
    }
    /// Out of the geode, over its edge, and onto the table.
    fn emerge(&mut self, i: usize, far: f64) {
        let Some(geode) = self.table().geode else { return };
        let (sin, cos) = WAYS[i].to_radians().sin_cos();
        let velocity = (cos * ROLL_OUT, sin * ROLL_OUT);
        self.ball = Ball::new((geode.at.0 + far * cos, geode.at.1 + far * sin), velocity);
        if far < geode.r + RADIUS {
            self.ball.hold = Hold::Geode(i, far);
        }
    }

    fn crack(&mut self, hard: f64, events: &mut Vec<Event>) {
        self.geode.hit = CRACKING;
        if self.geode.open {
            return self.score(What::Crystal, 0, hard, CRYSTAL, events);
        }
        self.geode.cracks += 1;
        self.score(What::Crack, self.geode.cracks.into(), hard, CRACK, events);
        if self.geode.cracks < self.cracks_needed() {
            return;
        }
        self.geode.opened = self.geode.opened.saturating_add(1);
        (self.geode.open, self.geode.inside, self.geode.next) = (true, INSIDE as u8, EMERGE);
        // So it isn't over as soon as it starts.
        self.grace = GRACE;
        self.score(What::Open, 0, hard, OPENED, events);
        self.work(Goal::Geode, hard, events);
    }

    fn roll_over(&mut self, i: usize, events: &mut Vec<Event>) {
        let rolls = &self.table().rolls;
        let set = rolls[i].set;
        self.rolled[i] = true;
        if self.rolled.iter().zip(rolls).any(|(&on, r)| r.set == set && !on) {
            return self.score(What::Roll, i, 0.0, ROLL, events);
        }
        for (on, _) in self.rolled.iter_mut().zip(rolls).filter(|(_, r)| r.set == set) {
            *on = false;
        }
        match set {
            0 => self.level = (self.level + 1).min(MOST_LEVEL),
            1 => self.grace = GRACE,
            _ => {}
        }
        self.score(What::Set, set, 0.0, SET, events);
    }

    /// In a hole, until it throws the ball out.
    fn stay(&mut self, i: usize, left: f64, events: &mut Vec<Event>) {
        let hole = self.table().holes[i];
        if left > 0.0 {
            // It rolls to the middle.
            self.ball.x += (hole.at.0 - self.ball.x) * 20.0 * STEP;
            self.ball.y += (hole.at.1 - self.ball.y) * 20.0 * STEP;
            self.ball.hold = Hold::Hole(i, left);
            return;
        }
        let stray = 1.0 + 0.1 * self.chance();
        self.place(hole.at, (hole.throw.0 * stray, hole.throw.1));
        self.ball.let_go = LET_GO;
        events.push(Event { what: What::Thrown, which: i, hard: hole.throw.0.hypot(hole.throw.1), points: 0, at: self.ball(), inside: false });
    }

    /// Along a ramp, or back out of it.
    fn ride(&mut self, i: usize, far: f64, speed: f64, events: &mut Vec<Event>) {
        let ramp = &self.table().ramps[i];
        let climbing = far < ramp.climb;
        let speed = speed + if climbing { -UPHILL } else { (CRUISE.0 - speed) * CRUISE.1 } * STEP;
        let now = far + speed * STEP;
        let (at, way) = ramp.at(now.clamp(0.0, ramp.length()));
        let velocity = (way.0 * speed, way.1 * speed);
        self.place(at, velocity);
        if now < 0.0 || now >= ramp.length() {
            return;
        }
        self.ball.hold = Hold::Ramp(i, now, speed);
        if climbing && now >= ramp.climb {
            self.combo = if self.combo_left > 0.0 { (self.combo + 1).min(MOST_COMBO) } else { 1 };
            // It counts from when the ball is back on the table.
            self.combo_left = COMBO + (ramp.length() - now) / CRUISE.0;
            self.score(What::Ramp, i, speed, RAMP * self.combo, events);
            self.work(Goal::Ramp, speed, events);
        }
    }

    /// Pinwheels slow down once there's no ball on them.
    fn whirl(&mut self) {
        let riding = |i| [&self.ball].into_iter().chain(&self.others).any(|b| matches!(b.hold, Hold::Pinwheel(w, _) if w == i));
        let carrying: Vec<bool> = (0..self.pinwheels.len()).map(riding).collect();
        for (w, _) in self.pinwheels.iter_mut().zip(carrying).filter(|(w, carrying)| !carrying && w.speed > 0.0) {
            w.turned = (w.turned + w.speed * STEP) % TAU;
            w.speed = (w.speed - (WHIRL_DRAG.0 * w.speed + WHIRL_DRAG.1) * STEP).max(0.0);
        }
    }

    /// Between two of a pinwheel's vanes, until a flipper lets go or it has been around once and is going up.
    fn around(&mut self, i: usize, far: f64, events: &mut Vec<Event>) {
        let wheel = self.table().pinwheels[i];
        let share = (far / TAU).min(1.0);
        let whirl = &mut self.pinwheels[i];
        let to = WHIRL.0 + (WHIRL.1 - WHIRL.0) * share;
        whirl.speed += (to - whirl.speed).clamp(-WHIRL_GAIN * STEP, WHIRL_GAIN * STEP);
        whirl.turned = (whirl.turned + whirl.speed * STEP) % TAU;
        let (turned, speed) = (whirl.turned, whirl.speed);
        // It goes around with the vanes, and settles between the nearest two.
        let (dx, dy) = less(self.ball(), wheel.at);
        let angle = dy.atan2(dx) + wheel.way * speed * STEP;
        let gap = TAU / VANES as f64;
        let between = ((angle - wheel.way * turned) / gap).rem_euclid(1.0) - 0.5;
        let angle = angle - between * gap * SETTLING * STEP;
        let out = dx.hypot(dy);
        let out = out + (RIDES * wheel.r - out) * SETTLING * STEP;
        let (sin, cos) = angle.sin_cos();
        let now = far + speed * STEP;
        let fast = wheel.way * speed * out;
        let ball = Ball::new((wheel.at.0 + out * cos, wheel.at.1 + out * sin), (-sin * fast, cos * fast));
        self.ball = Ball { hold: Hold::Pinwheel(i, now), ..ball };
        if far < TAU && now >= TAU {
            self.score(What::Around, i, speed, AROUND, events);
        }
        // Straight up, or as good as.
        if now >= TAU && -wheel.way * cos > 0.96 {
            self.ball.hold = Hold::Flung(i, now);
        }
    }

    /// Off a pinwheel, whichever way it was carrying the ball.
    fn fling(&mut self, i: usize, far: f64, events: &mut Vec<Event>) {
        let wheel = self.table().pinwheels[i];
        let (dx, dy) = less(self.ball(), wheel.at);
        let out = dx.hypot(dy).max(1e-9);
        let share = (far / TAU).min(1.0);
        let speed = FLING.0 + (FLING.1 - FLING.0) * share;
        let fast = wheel.way * speed / out;
        self.ball = Ball::new(self.ball(), (-dy * fast, dx * fast));
        events.push(Event { what: What::Flung, which: i, hard: speed, points: 0, at: self.ball(), inside: false });
    }

    /// Onto a ramp or a pinwheel, or into a hole or a machine, if the ball has just got to one.
    fn grab(&mut self, was: Point, events: &mut Vec<Event>) {
        let table = self.table();
        for (i, ramp) in table.ramps.iter().enumerate() {
            let (mouth, way) = ramp.at(0.0);
            let past = |p: Point| (p.0 - mouth.0) * way.0 + (p.1 - mouth.1) * way.1;
            let aside = (self.ball.x - mouth.0) * way.1 - (self.ball.y - mouth.1) * way.0;
            if past(was) < 0.0 && past(self.ball()) >= 0.0 && aside.abs() < RAMP_SIDE {
                let speed = self.ball.vx * way.0 + self.ball.vy * way.1;
                self.ball.hold = Hold::Ramp(i, 0.0, speed);
                events.push(Event { what: What::Climb, which: i, hard: speed, points: 0, at: self.ball(), inside: false });
                return;
            }
        }
        if let Some(m) = table.machine.filter(|m| was.1 >= m.bottom() && self.ball.y < m.bottom() && (self.ball.x - m.door).abs() < DOOR) {
            return self.go_in(m, self.ball.vx.hypot(self.ball.vy), events);
        }
        for (i, hole) in table.holes.iter().enumerate() {
            let taken = self.others.iter().any(|b| matches!(b.hold, Hold::Hole(h, _) if h == i));
            if !taken && self.ball.let_go == 0.0 && (self.ball.x - hole.at.0).hypot(self.ball.y - hole.at.1) < REACH {
                let hard = self.ball.vx.hypot(self.ball.vy);
                (self.ball.vx, self.ball.vy) = (0.0, 0.0);
                self.ball.hold = Hold::Hole(i, HOLD);
                self.score(What::Caught, i, hard, CATCH, events);
                self.work(Goal::Hole(i), hard, events);
                return;
            }
        }
        for (i, wheel) in table.pinwheels.iter().enumerate() {
            let away = |p: Point| (p.0 - wheel.at.0).hypot(p.1 - wheel.at.1);
            let taken = self.others.iter().any(|b| matches!(b.hold, Hold::Pinwheel(w, _) if w == i));
            if !taken && self.catches(i) && away(was) >= wheel.r && away(self.ball()) < wheel.r {
                let hard = self.ball.vx.hypot(self.ball.vy);
                self.ball.hold = Hold::Pinwheel(i, 0.0);
                self.score(What::Ride, i, hard, RIDE, events);
                self.work(Goal::Pinwheel, hard, events);
                return;
            }
        }
    }

    fn turn(&mut self, i: usize, events: &mut Vec<Event>) {
        let s = &mut self.spinners[i];
        if s.speed == 0.0 {
            return;
        }
        let was = s.turned;
        let speed = s.speed;
        s.turned += speed * STEP;
        s.speed = (speed - (SPIN_DRAG.0 * speed + SPIN_DRAG.1) * STEP).max(0.0);
        let around = was.floor() != s.turned.floor();
        if s.speed == 0.0 {
            // It swings back to hanging straight.
            s.turned = s.turned.round();
        }
        s.turned = s.turned.rem_euclid(2.0);
        if around {
            self.score(What::Spin, i, speed, TURN, events);
        }
    }

    fn hit_light(&mut self, i: usize, hard: f64, events: &mut Vec<Event>) {
        let needed = self.needed();
        if self.hot > 0.0 || self.lights[i] >= needed {
            return self.score(What::Light, i, hard, LIT, events);
        }
        self.lights[i] += 1;
        self.tally.lit = self.tally.lit.saturating_add(u32::from(self.lights[i] == needed));
        self.score(What::Light, i, hard, LIGHT, events);
        if self.lights.iter().all(|&n| n >= needed) {
            self.score(What::Hot, 0, hard, ALL_LIT.saturating_mul(self.tally.hot.saturating_add(1)), events);
            self.tally.hot = self.tally.hot.saturating_add(1);
            self.hot = HOT;
        }
    }

    fn step(&mut self, events: &mut Vec<Event>) {
        let was = self.ball();
        self.blow(events);
        let under = self.under(was);
        let b = &mut self.ball;
        b.vy += GRAVITY * STEP * if under { SINKS } else { 1.0 };
        let speed = b.vx.hypot(b.vy);
        let slowed = 1.0 - (DRAG + if under { THICKER * speed } else { 0.0 }) * STEP;
        let kept = if speed > FASTEST { FASTEST / speed } else { slowed };
        b.vx *= kept;
        b.vy *= kept;
        b.x += b.vx * STEP;
        b.y += b.vy * STEP;

        if self.under(self.ball()) != under && self.ball.vy.abs() > SPLASH {
            events.push(Event { what: What::Splash, which: under.into(), hard: self.ball.vy.abs(), points: 0, at: self.ball(), inside: false });
        }

        let table = self.table();
        for (i, &(a, b)) in table.spinners.iter().enumerate() {
            if let Some(across) = crossed(was, self.ball(), a, b) {
                let speed = (across.abs() / STEP * SPIN.0).min(SPIN_FASTEST);
                self.spinners[i].speed = self.spinners[i].speed.max(speed);
                self.ball.vx *= 1.0 - SPIN.1;
                self.ball.vy *= 1.0 - SPIN.1;
            }
        }
        for (i, &(a, b)) in table.lanes.iter().enumerate() {
            if self.ball.vy < 0.0 && crossed(was, self.ball(), a, b).is_some() {
                self.score(What::Lane, i, -self.ball.vy, LANE, events);
            }
        }
        for wall in &table.walls {
            if let Some(c) = touch(self.ball(), wall.nearest(self.ball()), THICK) {
                self.bounce(&c, WALL, events);
            }
        }
        if let Some(m) = table.machine.filter(|m| !self.opens(m)) {
            let door = Shape::Line((m.door - DOOR, m.bottom()), (m.door + DOOR, m.bottom()));
            if let Some(c) = touch(self.ball(), door.nearest(self.ball()), THICK) {
                self.bounce(&c, WALL, events);
            }
        }
        for &(a, b) in &table.gates {
            if let Some(mut c) = self.shut(a, b) {
                c.depth = c.depth.min(GATE_PUSH);
                self.bounce(&c, GATE, events);
            }
        }
        for (i, drop) in table.drops.iter().enumerate() {
            if self.down[i] {
                continue;
            }
            if let Some(c) = touch(self.ball(), Shape::Line(drop.line.0, drop.line.1).nearest(self.ball()), THICK) {
                let hard = self.closing(&c);
                self.bounce(&c, WALL, &mut Vec::new());
                if hard > COUNTS {
                    self.knock_down(i, hard, events);
                }
            }
        }
        for (i, roll) in table.rolls.iter().enumerate() {
            let away = |p: Point| (p.0 - roll.at.0).hypot(p.1 - roll.at.1);
            if away(was) >= ROLLS && away(self.ball()) < ROLLS {
                self.roll_over(i, events);
            }
        }
        for (i, light) in table.lights.iter().enumerate() {
            if let Some(c) = touch(self.ball(), light.at, light.r) {
                let hard = self.closing(&c);
                self.bounce(&c, RUBBER, &mut Vec::new());
                if hard > COUNTS {
                    self.hit_light(i, hard, events);
                }
            }
        }
        for (i, veg) in table.vegs.iter().enumerate() {
            // Only the nearest, so a ball in the notch between two slices chops one of them.
            let pieces = (0..PIECES).filter(|&p| on_board(self.chopped[i], p));
            let touching = pieces.filter_map(|p| Some((p, touch(self.ball(), veg.line(p).nearest(self.ball()), veg.r)?)));
            let Some((piece, c)) = touching.max_by(|a, b| a.1.depth.total_cmp(&b.1.depth)) else { continue };
            let hard = self.closing(&c);
            self.bounce(&c, RUBBER, &mut Vec::new());
            if hard > 0.0 && self.chopping[i] == 0.0 {
                let slow = (HOP + self.closing(&c)).max(0.0);
                self.ball.vx += c.normal.0 * slow;
                self.ball.vy += c.normal.1 * slow;
                self.chop(i, piece, hard, events);
            }
        }
        if let Some(c) = table.geode.and_then(|g| touch(self.ball(), g.at, g.r)) {
            let hard = self.closing(&c);
            self.bounce(&c, RUBBER, &mut Vec::new());
            if hard > COUNTS && self.geode.hit == 0.0 {
                self.crack(hard, events);
            }
        }
        for (i, sling) in table.slings.iter().enumerate() {
            let [a, b, c] = sling.0;
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let on = Shape::Line(from, to).nearest(self.ball());
                let Some(contact) = touch(self.ball(), on, THICK) else { continue };
                // Its ends are posts, and don't kick.
                let post = on == from || on == to;
                let hard = self.closing(&contact);
                if (from, to) == (a, b) && !post && hard > SLING_NEEDS {
                    self.kick(&contact, SLING_KICK);
                    self.score(What::Sling, i, hard, SLING, events);
                } else {
                    self.bounce(&contact, RUBBER, events);
                }
            }
        }
        for (i, bumper) in table.bumpers.iter().enumerate() {
            let hit = touch(self.ball(), bumper.at, bumper.r).filter(|c| self.closing(c) > 0.0);
            if let Some(c) = hit {
                let hard = self.closing(&c);
                self.kick(&c, BUMPER_KICK);
                self.score(What::Bumper, i, hard, BUMPER << self.level, events);
                self.work(Goal::Bumper, hard, events);
            }
        }
        for flipper in &table.flippers {
            if let Some(c) = meet(self.ball(), flipper, self.swing(flipper.side)) {
                self.tally.run = 0;
                self.bounce(&c, FLIPPER, events);
            }
        }

        if self.ball.y > HEIGHT + RADIUS {
            return self.lose(events);
        }
        let (x, y) = table.launch;
        if !self.within && self.others.is_empty() && (self.ball.x - x).abs() < 2.0 * RADIUS && self.ball.y >= y && self.ball.vy >= 0.0 {
            return self.wait();
        }
        self.grab(was, events);
        self.unstick();
    }

    /// Bellows blow for a moment once a ball falls into them, for as long as it's still there.
    fn blow(&mut self, events: &mut Vec<Event>) {
        let table = self.table();
        let fastest = if table.tide.is_some() { LIFT } else { BLOW.2 };
        for (i, &(x, y)) in table.bellows.iter().enumerate() {
            let above = (self.ball.x - x).abs() < MOUTH;
            if self.full(i) && above && self.ball.y > y && self.ball.vy > 0.0 {
                self.bellows[i] = Bellows { full: false, blowing: BLOW.0 };
                self.score(What::Blown, i, self.ball.vy, BLOWN, events);
            }
            if self.bellows[i].blowing > 0.0 && above && self.ball.vy > -fastest {
                self.ball.vy = (self.ball.vy - BLOW.1 * STEP).max(-fastest);
            }
        }
    }

    fn lose(&mut self, events: &mut Vec<Event>) {
        if self.within {
            self.leaving = Some(Way::Down);
            return self.wait();
        }
        let at = self.ball();
        if !self.others.is_empty() || self.geode.inside > 0 {
            self.ball = if self.others.is_empty() { self.hatched() } else { self.others.remove(0) };
            self.lost = true;
            events.push(Event { what: What::Gone, which: 0, hard: 0.0, points: 0, at, inside: false });
            return;
        }
        self.returned = self.grace > 0.0;
        self.grace = 0.0;
        if !self.returned {
            self.balls -= 1;
            self.tally.ball = 0;
            self.level = 0;
            self.combo = 0;
            if let Some(small) = &mut self.small {
                small.level = 0;
            }
            self.bellows.iter_mut().for_each(|b| b.full = true);
        }
        self.tally.run = 0;
        self.nudges = NUDGES;
        let what = if self.returned { What::Returned } else { What::Lost };
        events.push(Event { what, which: 0, hard: 0.0, points: 0, at, inside: false });
        self.wait();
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
        let most = (GRIP * push).min(ROLLING * along.abs());
        b.vx += ny * most.copysign(along);
        b.vy -= nx * most.copysign(along);
        events.push(Event { what: What::Knock, which: 0, hard: into, points: 0, at: self.ball(), inside: false });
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
        if (x - self.ball.near.0).hypot(y - self.ball.near.1) > STUCK.0 || self.left.held || self.right.held {
            (self.ball.near, self.ball.idle) = ((x, y), 0.0);
            return;
        }
        self.ball.idle += STEP;
        if self.ball.idle > STUCK.1 {
            self.ball.idle = 0.0;
            self.ball.vx = SHOVE * 0.5 * self.chance();
            self.ball.vy = -SHOVE;
        }
    }

    /// Compact binary snapshot, everything in motion included.
    pub fn save(&self) -> Vec<u8> {
        let flags = [self.waiting, self.left.held, self.right.held, self.returned];
        let mut out = vec![SAVE_VERSION, flags.iter().rev().fold(0, |n, &on| n << 1 | u8::from(on))];
        out.extend([self.table as u8, self.balls]);
        out.extend(self.seed.to_le_bytes());
        let t = &self.tally;
        let counts = [self.chances, t.points, t.ball, t.best_ball, t.run, t.best_run, t.lit, t.hot, t.jobs, self.combo];
        out.extend(counts.into_iter().flat_map(u32::to_le_bytes));
        out.extend(&self.lights);
        out.extend(self.bellows.iter().map(|b| u8::from(b.full)));
        out.extend(self.down.iter().chain(&self.rolled).map(|&on| u8::from(on)));
        out.extend(&self.chopped);
        out.extend([self.level, self.step, self.done]);
        let b = &self.ball;
        let (held, hold) = b.hold.save();
        out.extend(held);
        let swings = [self.left, self.right].map(|s| [s.angle, s.speed]);
        let rest = [self.ball.near.0, self.ball.near.1, self.ball.idle, self.owed, self.hot, self.grace, self.nudges, self.ball.let_go, self.combo_left];
        let numbers = [b.x, b.y, b.vx, b.vy].into_iter().chain(swings.into_iter().flatten()).chain(rest).chain(hold).chain(self.rising.iter().copied());
        let numbers = numbers.chain(self.bellows.iter().map(|b| b.blowing));
        let numbers = numbers.chain(self.spinners.iter().flat_map(|s| [s.turned, s.speed]));
        let numbers = numbers.chain(self.table().tide.iter().flat_map(|_| [self.tide, self.water]));
        let numbers = numbers.chain(self.chopping.iter().copied()).chain((!self.chopped.is_empty()).then_some(self.fresh));
        let numbers = numbers.chain(self.pinwheels.iter().flat_map(|w| [w.turned, w.speed]));
        out.extend(numbers.flat_map(f64::to_le_bytes));
        if self.table().geode.is_some() {
            let g = &self.geode;
            out.extend([g.cracks, g.opened, g.open.into(), g.inside, self.others.len() as u8]);
            out.extend([g.hit, g.next].into_iter().flat_map(f64::to_le_bytes));
            for b in &self.others {
                let (held, hold) = b.hold.save();
                out.extend(held);
                let numbers = [b.x, b.y, b.vx, b.vy, b.near.0, b.near.1, b.idle, b.let_go, hold[0], hold[1]];
                out.extend(numbers.into_iter().flat_map(f64::to_le_bytes));
            }
        }
        if let Some(small) = &self.small {
            out.extend(small.save());
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut data = Reader(data);
        let game = Game::read(&mut data, false)?;
        data.0.is_empty().then_some(game)
    }
    /// One table, and then the little machine on it.
    fn read(data: &mut Reader, within: bool) -> Option<Self> {
        let [version, flags] = data.take()?;
        let first = version == 1;
        if (!first && version != SAVE_VERSION) || flags > if first { 7 } else { 15 } {
            return None;
        }
        let [table, balls] = if first { [PLAIN as u8, BALLS] } else { data.take()? };
        if usize::from(table) >= Table::all().len() || balls > MOST_BALLS {
            return None;
        }
        let table = usize::from(table);
        if within && Table::all()[table].small.is_none() {
            return None;
        }
        let mut game = Game::at(table, within, u64::from_le_bytes(data.take()?));
        game.balls = balls;
        game.chances = data.count()?;
        if !first {
            let t = &mut game.tally;
            for n in [&mut t.points, &mut t.ball, &mut t.best_ball, &mut t.run, &mut t.best_run, &mut t.lit, &mut t.hot, &mut t.jobs, &mut game.combo] {
                *n = data.count()?;
            }
            for n in &mut game.lights {
                [*n] = data.take()?;
            }
            for b in &mut game.bellows {
                b.full = data.flag()?;
            }
        }
        let mut hold = (0, 0);
        if !first {
            for on in game.down.iter_mut().chain(&mut game.rolled) {
                *on = data.flag()?;
            }
            for cut in &mut game.chopped {
                [*cut] = data.take()?;
            }
            [game.level, game.step, game.done] = data.take()?;
            let [kind, which] = data.take()?;
            hold = (kind, usize::from(which));
        }
        let on = |bit: u8| flags >> bit & 1 == 1;
        game.waiting = on(0);
        game.returned = on(3);
        game.ball = data.ball()?;
        for (swing, held) in [(&mut game.left, on(1)), (&mut game.right, on(2))] {
            *swing = Swing { held, angle: data.number(0.0..=stroke())?, speed: data.number(-FALL.0..=FLIP.0)? };
        }
        (game.ball.near, game.ball.idle) = data.idle()?;
        game.owed = data.number(0.0..=STEP)?;
        if !first {
            game.hot = data.number(0.0..=HOT)?;
            game.grace = data.number(0.0..=GRACE)?;
            game.nudges = data.number(0.0..=NUDGES)?;
            game.ball.let_go = data.number(0.0..=LET_GO)?;
            game.combo_left = data.number(0.0..=COMBO * 10.0)?;
            let hold_numbers = [data.number(f64::MIN..=f64::MAX)?, data.number(f64::MIN..=f64::MAX)?];
            game.ball.hold = game.held(hold, hold_numbers)?;
            for r in &mut game.rising {
                *r = data.number(0.0..=RISE.0)?;
            }
            for b in &mut game.bellows {
                b.blowing = data.number(0.0..=BLOW.0)?;
            }
            for s in &mut game.spinners {
                *s = Spinner { turned: data.number(0.0..=2.0)?, speed: data.number(0.0..=SPIN_FASTEST)? };
            }
            if game.table().tide.is_some() {
                game.tide = data.number(0.0..=1.0)?;
                game.water = data.number(0.0..=LOW_WATER)?;
            }
            for left in &mut game.chopping {
                *left = data.number(0.0..=CHOPS)?;
            }
            if !game.chopped.is_empty() {
                game.fresh = data.number(0.0..=FRESH)?;
            }
            for w in &mut game.pinwheels {
                *w = Whirl { turned: data.number(0.0..=TAU)?, speed: data.number(0.0..=WHIRL.1)? };
            }
            if game.table().geode.is_some() {
                let [cracks, opened] = data.take()?;
                let open = data.flag()?;
                let [inside, others] = data.take()?;
                game.geode = Geode { cracks, opened, open, inside, hit: data.number(0.0..=CRACKING)?, next: data.number(0.0..=EMERGE)? };
                if usize::from(inside) + usize::from(others) > INSIDE {
                    return None;
                }
                for _ in 0..others {
                    let [kind, which] = data.take()?;
                    let mut ball = data.ball()?;
                    (ball.near, ball.idle) = data.idle()?;
                    ball.let_go = data.number(0.0..=LET_GO)?;
                    let hold = [data.number(f64::MIN..=f64::MAX)?, data.number(f64::MIN..=f64::MAX)?];
                    ball.hold = game.held((kind, which.into()), hold)?;
                    game.others.push(ball);
                }
            }
        }
        if game.small.is_some() {
            let small = Game::read(data, true)?;
            if small.table != table || (game.waiting && !small.waiting) {
                return None;
            }
            game.small = Some(Box::new(small));
        }
        let needed = game.needed();
        let wrong = game.lights.iter().any(|&n| n > needed) || (game.over() && !game.waiting) || (game.hot > 0.0 && game.tally.hot == 0)
            || game.level > MOST_LEVEL
            || game.chopped.iter().any(|&cut| cut > ALL_CHOPPED || (1..PIECES).any(|i| cut >> i & 1 > cut >> ((i - 1) / 2) & 1))
            || (game.fresh > 0.0) != (!game.chopped.is_empty() && game.chopped.iter().all(|&cut| cut == ALL_CHOPPED))
            || game.combo > MOST_COMBO
            || (game.geode.open && game.geode.opened == 0)
            || (!game.geode.open && (game.geode.cracks >= game.cracks_needed() || game.geode.inside > 0 || !game.others.is_empty()))
            || (game.waiting && !game.others.is_empty())
            || (game.waiting && game.ball.hold != Hold::Free)
            || game.task().map_or(game.step > 0 || game.done > 0, |t| t.left == 0)
            || (game.task().is_none() && !game.table().jobs.is_empty());
        if wrong {
            return None;
        }
        // The table may have changed since. A ball that's now inside something starts over.
        let clear = |b: &Ball| !b.free() || game.buried_at(b.at()) <= RADIUS / 2.0;
        let others: Vec<Ball> = game.others.iter().copied().filter(clear).collect();
        let start_over = game.waiting || !clear(&game.ball);
        game.others = others;
        if start_over && !game.others.is_empty() {
            game.ball = game.others.remove(0);
        } else if start_over {
            game.geode.inside = 0;
            game.wait();
        }
        Some(game)
    }

    /// What a save says has hold of the ball.
    fn held(&self, (kind, which): (u8, usize), [a, b]: [f64; 2]) -> Option<Hold> {
        let table = self.table();
        match kind {
            0 if which == 0 && a == 0.0 && b == 0.0 => Some(Hold::Free),
            1 if which < table.holes.len() && (0.0..=HOLD).contains(&a) && b == 0.0 => Some(Hold::Hole(which, a)),
            3 if which < INSIDE && table.geode.is_some_and(|g| (0.0..=g.r + RADIUS).contains(&a)) && b == 0.0 => Some(Hold::Geode(which, a)),
            4 | 5 if which < table.pinwheels.len() && (0.0..=2.5 * TAU).contains(&a) && b == 0.0 => {
                Some(if kind == 4 { Hold::Pinwheel(which, a) } else { Hold::Flung(which, a) })
            }
            2 if (0.0..=table.ramps.get(which)?.length()).contains(&a) && b.abs() <= 2.0 * FASTEST => Some(Hold::Ramp(which, a, b)),
            _ => None,
        }
    }

    /// How far the ball is into anything on the table.
    pub fn buried(&self) -> f64 {
        self.buried_at(self.ball())
    }
    /// And how far one that's here would be.
    pub fn buried_at(&self, at: Point) -> f64 {
        let table = self.table();
        let walls = table.walls.iter().map(|w| touch(at, w.nearest(at), THICK));
        let slings = table.slings.iter().flat_map(|s| {
            let [a, b, c] = s.0;
            [(a, b), (b, c), (c, a)].map(|(from, to)| touch(at, Shape::Line(from, to).nearest(at), THICK))
        });
        let bumpers = table.bumpers.iter().map(|b| touch(at, b.at, b.r));
        let lights = table.lights.iter().map(|l| touch(at, l.at, l.r));
        let up = table.drops.iter().zip(&self.down).filter(|(_, down)| !**down);
        let targets = up.map(|(d, _)| touch(at, Shape::Line(d.line.0, d.line.1).nearest(at), THICK));
        let vegs = table.vegs.iter().zip(self.pieces()).flat_map(|(v, on)| {
            (0..PIECES).filter(move |i| on >> i & 1 == 1).map(move |i| touch(at, v.line(i).nearest(at), v.r))
        });
        let geode = table.geode.iter().map(|g| touch(at, g.at, g.r));
        let flippers = table.flippers.iter().map(|f| meet(at, f, self.swing(f.side)));
        vegs.chain(geode).chain(walls).chain(slings).chain(lights).chain(targets).chain(bumpers).chain(flippers).flatten().map(|c| c.depth).fold(0.0, f64::max)
    }
}

/// A table by its number, or the little machine on it.
fn find(table: usize, within: bool) -> &'static Table {
    let on = &Table::all()[table];
    if within { on.small.as_deref().unwrap_or(on) } else { on }
}

/// A bit for every piece of a vegetable.
const ALL_CHOPPED: u8 = (1 << PIECES) - 1;
/// Whether a piece is there: it hasn't been chopped, and what it was part of has.
fn on_board(chopped: u8, piece: usize) -> bool {
    chopped >> piece & 1 == 0 && (piece == 0 || chopped >> ((piece - 1) / 2) & 1 == 1)
}

impl Hold {
    /// What kind it is and which one, and its numbers.
    fn save(&self) -> ([u8; 2], [f64; 2]) {
        match *self {
            Hold::Free => ([0, 0], [0.0; 2]),
            Hold::Hole(i, left) => ([1, i as u8], [left, 0.0]),
            Hold::Ramp(i, far, speed) => ([2, i as u8], [far, speed]),
            Hold::Geode(i, far) => ([3, i as u8], [far, 0.0]),
            Hold::Pinwheel(i, far) => ([4, i as u8], [far, 0.0]),
            Hold::Flung(i, far) => ([5, i as u8], [far, 0.0]),
        }
    }
}

/// A saved game, from wherever it's been read up to.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*taken)
    }
    fn flag(&mut self) -> Option<bool> {
        match self.take()? {
            [n @ 0..=1] => Some(n == 1),
            _ => None,
        }
    }
    fn count(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn number(&mut self, within: std::ops::RangeInclusive<f64>) -> Option<f64> {
        self.take().map(f64::from_le_bytes).filter(|n| within.contains(n))
    }
    /// Where a ball is, and how fast it's going.
    fn ball(&mut self) -> Option<Ball> {
        let speeds = -FASTEST * 2.0..=FASTEST * 2.0;
        let at = (self.number(0.0..=WIDTH)?, self.number(0.0..=HEIGHT + 1.0)?);
        Some(Ball::new(at, (self.number(speeds.clone())?, self.number(speeds)?)))
    }
    fn idle(&mut self) -> Option<(Point, f64)> {
        let near = (self.number(f64::MIN..=f64::MAX)?, self.number(f64::MIN..=f64::MAX)?);
        Some((near, self.number(0.0..=STUCK.1 + STEP)?))
    }
}

/// How far the ball went through a line, if it did: more than 0 for one way, and less for the other.
fn crossed(was: Point, now: Point, a: Point, b: Point) -> Option<f64> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx.hypot(dy);
    let past = |p: Point| ((p.0 - a.0) * dy - (p.1 - a.1) * dx) / length;
    let along = ((now.0 - a.0) * dx + (now.1 - a.1) * dy) / length;
    let (before, after) = (past(was), past(now));
    ((before < 0.0) != (after < 0.0) && (0.0..=length).contains(&along)).then_some(after - before)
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

/// Two balls against each other. Only one that nothing has hold of is moved by it. Returns how hard they hit.
fn clack(a: &mut Ball, b: &mut Ball) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let away = dx.hypot(dy);
    let depth = 2.0 * RADIUS - away;
    if depth <= 0.0 {
        return 0.0;
    }
    let (nx, ny) = if away > 1e-9 { (dx / away, dy / away) } else { (1.0, 0.0) };
    // How much of it each of them takes.
    let (share_a, share_b) = match (a.free(), b.free()) {
        (true, true) => (0.5, 0.5),
        (free, _) => (f64::from(u8::from(free)), f64::from(u8::from(!free))),
    };
    let push = depth.min(APART);
    a.x -= nx * push * share_a;
    a.y -= ny * push * share_a;
    b.x += nx * push * share_b;
    b.y += ny * push * share_b;
    let hard = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
    if hard <= 0.0 {
        return 0.0;
    }
    let change = hard * if hard < SETTLES { 1.0 } else { 1.0 + CLACK };
    a.vx -= nx * change * share_a;
    a.vy -= ny * change * share_a;
    b.vx += nx * change * share_b;
    b.vy += ny * change * share_b;
    hard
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
