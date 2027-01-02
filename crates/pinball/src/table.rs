//! What a table is made of, and how it's read from text. `tables/plain.txt` lists the words.

use std::sync::LazyLock;

pub const WIDTH: f64 = 10.0;
pub const HEIGHT: f64 = 18.0;
/// A ball's.
pub const RADIUS: f64 = 0.24;
/// How far a wall's surface is from the middle of its line.
pub const THICK: f64 = 0.07;

pub type Point = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Line(Point, Point),
    /// The middle, the radius, and where it starts and ends, in degrees clockwise from the right.
    Arc(Point, f64, f64, f64),
}

/// Something round: a bumper, or a light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub at: Point,
    pub r: f64,
}

/// A triangle. The side between the first two corners kicks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sling(pub [Point; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flipper {
    pub side: Side,
    /// Where it turns.
    pub at: Point,
}

/// One in a bank of targets that go down when they're hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub bank: usize,
    pub line: (Point, Point),
}

/// Something long on a cutting board. A hit chops it in two, another chops a half in two again, and one
/// more sweeps a slice away. The slices are round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veg {
    pub at: Point,
    /// Half as thick as it is.
    pub r: f64,
    /// How far it's turned from lying level, in degrees clockwise.
    pub turn: f64,
}

/// The whole of it, its halves, and its slices. Chopping `i` leaves `2 * i + 1` and `2 * i + 2`.
pub const PIECES: usize = 7;
/// How far apart they are. It's too narrow for a ball.
const CUT: f64 = 0.1;

impl Veg {
    /// Half as long as a piece is, ends and all.
    pub fn half(&self, piece: usize) -> f64 {
        let half = |cuts: f64| (4.0 * self.r + 1.5 * CUT - cuts * CUT / 2.0) / (cuts + 1.0);
        half([0.0, 1.0, 1.0, 3.0, 3.0, 3.0, 3.0][piece])
    }
    /// The middle of a piece.
    pub fn middle(&self, piece: usize) -> Point {
        let half = self.half(piece);
        // They're all in a row, as long as the whole of it was.
        let place = piece + 1 - (piece + 1).next_power_of_two() / if (piece + 1).is_power_of_two() { 1 } else { 2 };
        let along = place as f64 * (2.0 * half + CUT) + half - self.half(0);
        let (sin, cos) = self.turn.to_radians().sin_cos();
        (self.at.0 + along * cos, self.at.1 + along * sin)
    }
    /// The line down the middle of a piece, from the middle of one of its round ends to the other.
    pub fn line(&self, piece: usize) -> Shape {
        let (x, y) = self.middle(piece);
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let reach = (self.half(piece) - self.r).max(1e-6);
        Shape::Line((x - reach * cos, y - reach * sin), (x + reach * cos, y + reach * sin))
    }
}

/// A place in a lane that lights as a ball rolls over it, in a set with others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    pub set: usize,
    pub at: Point,
}

/// It catches a ball, holds it for a moment, and throws it out this fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub at: Point,
    pub throw: Point,
}

/// It catches a ball, and carries it around until a flipper lets it go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinwheel {
    pub at: Point,
    pub r: f64,
    /// 1 for clockwise, and -1 for the other way.
    pub way: f64,
}

/// A little pinball machine on the table. A ball that's shot in at the bottom is played in there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    /// Its top left corner.
    pub at: Point,
    /// How big it is, next to the table it's on.
    pub size: f64,
    /// The middle of the way in, across.
    pub door: f64,
    /// The targets that stand in front of the way in. It opens once they're all down, until a ball has gone in.
    pub bank: usize,
}
/// Half the width of the way in.
pub const DOOR: f64 = 0.55;
/// How far its front corners come down past the way in, so a near miss is turned toward it.
const LIP: f64 = 0.35;

impl Machine {
    pub fn bottom(&self) -> f64 {
        self.at.1 + HEIGHT * self.size
    }
    /// Around it. The top comes to a point, so a ball can't rest there.
    fn walls(&self) -> Vec<Shape> {
        let ((x, y), right, bottom) = (self.at, self.at.0 + WIDTH * self.size, self.bottom());
        let left = [(self.door - DOOR, bottom), (x, bottom + LIP), (x, y)];
        let rest = [((x + right) / 2.0, y - 0.5), (right, y), (right, bottom + LIP), (self.door + DOOR, bottom)];
        let all: Vec<Point> = left.into_iter().chain(rest).collect();
        all.windows(2).map(|p| Shape::Line(p[0], p[1])).collect()
    }
}

/// A track over the table, from its mouth to where it lets the ball back down.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    /// How much of it is uphill. A ball that's too slow for that rolls back out.
    pub climb: f64,
    /// Points close together along its middle, and how far along each one is.
    pub path: Vec<Point>,
    pub far: Vec<f64>,
}

/// What one step of a job asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Bumper,
    Ramp,
    /// A whole bank of targets.
    Bank,
    /// Any piece of a vegetable.
    Chop,
    /// Cracking the geode all the way open.
    Geode,
    /// Going all the way around on a pinwheel.
    Pinwheel,
    /// Getting into the little machine.
    Dive,
    Hole(usize),
}

/// What to do, in order, and how many times.
pub type Job = Vec<(Goal, u8)>;

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub walls: Vec<Shape>,
    /// A ball only goes through one to the left, facing from the first point to the second.
    pub gates: Vec<(Point, Point)>,
    pub bumpers: Vec<Round>,
    pub slings: Vec<Sling>,
    pub flippers: Vec<Flipper>,
    /// Hitting one lights it, and lighting them all makes everything score more for a while.
    pub lights: Vec<Round>,
    /// Knocking down a whole bank fills the bellows with its number, or brings in the tide.
    pub drops: Vec<Drop>,
    /// Chopping up all of one fills the bellows that come after the banks'. Once they're all gone, every one
    /// of the bellows is full, and there are fresh ones.
    pub vegs: Vec<Veg>,
    /// A hard, round stone that cracks a little more with each hit, until it opens and lets out more balls.
    pub geode: Option<Round>,
    pub pinwheels: Vec<Pinwheel>,
    /// Lighting all of the first set makes bumpers worth more. All of the second brings back
    /// the time in which a lost ball comes back.
    pub rolls: Vec<Roll>,
    pub holes: Vec<Hole>,
    pub ramps: Vec<Ramp>,
    /// One after another, and then from the start again.
    pub jobs: Vec<Job>,
    /// A ball goes through one, and sets it turning.
    pub spinners: Vec<(Point, Point)>,
    /// A ball scores by crossing one on its way up.
    pub lanes: Vec<(Point, Point)>,
    /// The mouth of each. A ball that falls into a full one is blown back up.
    pub bellows: Vec<Point>,
    /// How high the tide comes, if the table has one. Then the bellows are full while it's over them.
    pub tide: Option<f64>,
    pub machine: Option<Machine>,
    /// The table in there. It has a little machine of its own, which leads back out to this one.
    pub small: Option<Box<Table>>,
    /// Where a ball waits to be launched.
    pub launch: Point,
}

/// Saved games refer to tables by their place here, so new ones go at the end.
static TABLES: LazyLock<Vec<Table>> = LazyLock::new(|| {
    let files = [
        include_str!("tables/plain.txt"),
        include_str!("tables/forge.txt"),
        include_str!("tables/reef.txt"),
        include_str!("tables/kitchen.txt"),
        include_str!("tables/mine.txt"),
        include_str!("tables/fair.txt"),
        include_str!("tables/arcade.txt"),
    ];
    let mut all: Vec<Table> = files.iter().map(|text| Table::parse(text).expect("the tests read these files")).collect();
    all[ARCADE].small = Table::parse(include_str!("tables/arcade-small.txt")).map(Box::new);
    all
});
pub const PLAIN: usize = 0;
pub const FORGE: usize = 1;
pub const REEF: usize = 2;
pub const KITCHEN: usize = 3;
pub const MINE: usize = 4;
pub const FAIR: usize = 5;
pub const ARCADE: usize = 6;

impl Table {
    pub fn all() -> &'static [Table] {
        &TABLES
    }

    pub fn parse(text: &str) -> Option<Table> {
        let mut table = Table::default();
        let mut middle = WIDTH / 2.0;
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            let mut words = line.split_whitespace().peekable();
            let both = words.next_if_eq(&"both").is_some();
            let word = words.next()?;
            if word == "job" {
                table.jobs.push(job(&words.collect::<Vec<_>>())?);
                continue;
            }
            let numbers: Vec<f64> = words.map(|w| w.parse().ok()).collect::<Option<_>>()?;
            if word == "middle" {
                let [x] = numbers[..] else { return None };
                middle = x;
                continue;
            }
            table.add(word, &numbers, None)?;
            if both {
                table.add(word, &numbers, Some(middle))?;
            }
        }
        let goals = table.jobs.iter().flatten().map(|&(goal, _)| goal);
        let possible = goals.into_iter().all(|goal| match goal {
            Goal::Bumper => !table.bumpers.is_empty(),
            Goal::Ramp => !table.ramps.is_empty(),
            Goal::Bank => !table.drops.is_empty(),
            Goal::Chop => !table.vegs.is_empty(),
            Goal::Geode => table.geode.is_some(),
            Goal::Pinwheel => !table.pinwheels.is_empty(),
            Goal::Dive => table.machine.is_some(),
            Goal::Hole(i) => i < table.holes.len(),
        });
        let guarded = table.machine.is_none_or(|m| table.drops.iter().any(|d| d.bank == m.bank));
        (possible && guarded && !table.flippers.is_empty() && table.launch != (0.0, 0.0)).then_some(table)
    }

    /// Mirrored around `mirror`, if there is one.
    fn add(&mut self, word: &str, numbers: &[f64], mirror: Option<f64>) -> Option<()> {
        let flip = |x: f64| mirror.map_or(x, |m| 2.0 * m - x);
        let points = || numbers.as_chunks::<2>().0.iter().map(|&[x, y]| (flip(x), y)).collect::<Vec<Point>>();
        let line = || (points()[0], points()[1]);
        match (word, numbers) {
            ("wall", _) if numbers.len() >= 4 && numbers.len().is_multiple_of(2) => {
                self.walls.extend(points().windows(2).map(|p| Shape::Line(p[0], p[1])));
            }
            ("arc", &[x, y, r, from, to]) if r > 0.0 && from < to => {
                let (from, to) = if mirror.is_some() { (180.0 - to, 180.0 - from) } else { (from, to) };
                self.walls.push(Shape::Arc((flip(x), y), r, from, to));
            }
            // Mirrored, the way through would be the other way around.
            ("gate", &[ax, ay, bx, by]) => {
                let (a, b) = ((flip(ax), ay), (flip(bx), by));
                self.gates.push(if mirror.is_some() { (b, a) } else { (a, b) });
            }
            ("bumper", &[x, y, r]) if r > 0.0 => self.bumpers.push(Round { at: (flip(x), y), r }),
            ("light", &[x, y, r]) if r > 0.0 => self.lights.push(Round { at: (flip(x), y), r }),
            // The ones on the other side are a bank of their own, and so are a set's.
            ("drop", &[bank, ax, ay, bx, by]) => {
                let bank = place(bank)? + usize::from(mirror.is_some());
                self.drops.push(Drop { bank, line: ((flip(ax), ay), (flip(bx), by)) });
            }
            ("veg", &[x, y, r, turn]) if r > 0.0 => {
                let turn = if mirror.is_some() { -turn } else { turn };
                self.vegs.push(Veg { at: (flip(x), y), r, turn });
            }
            ("geode", &[x, y, r]) if r > 0.0 && mirror.is_none() => self.geode = Some(Round { at: (x, y), r }),
            ("pinwheel", &[x, y, r, way]) if r > 0.0 && way.abs() == 1.0 => {
                let way = if mirror.is_some() { -way } else { way };
                self.pinwheels.push(Pinwheel { at: (flip(x), y), r, way });
            }
            ("roll", &[set, x, y]) => self.rolls.push(Roll { set: place(set)?, at: (flip(x), y) }),
            ("hole", &[x, y, vx, vy]) => {
                let vx = if mirror.is_some() { -vx } else { vx };
                self.holes.push(Hole { at: (flip(x), y), throw: (vx, vy) });
            }
            ("ramp", &[climb, ref path @ ..]) if climb > 0.0 && path.len() >= 6 && path.len().is_multiple_of(2) => {
                let corners: Vec<Point> = path.as_chunks::<2>().0.iter().map(|&[x, y]| (flip(x), y)).collect();
                self.ramps.push(Ramp::through(climb, &corners)?);
            }
            ("spinner", &[_, _, _, _]) => self.spinners.push(line()),
            ("lane", &[_, _, _, _]) => self.lanes.push(line()),
            ("bellows", &[x, y]) => self.bellows.push((flip(x), y)),
            ("sling", &[_, _, _, _, _, _]) => {
                let corners = points();
                self.slings.push(Sling([corners[0], corners[1], corners[2]]));
            }
            ("flipper", &[x, y]) => {
                let side = if mirror.is_some() { Side::Right } else { Side::Left };
                self.flippers.push(Flipper { side, at: (flip(x), y) });
            }
            ("tide", &[y]) if (0.0..HEIGHT).contains(&y) && mirror.is_none() => self.tide = Some(y),
            ("machine", &[x, y, size, door, bank]) if size > 0.0 && mirror.is_none() => {
                let machine = Machine { at: (x, y), size, door, bank: place(bank)? };
                self.walls.extend(machine.walls());
                self.machine = Some(machine);
            }
            ("launch", &[x, y]) if mirror.is_none() => self.launch = (x, y),
            _ => return None,
        }
        Some(())
    }
}

/// A bank's or a set's number.
fn place(n: f64) -> Option<usize> {
    (0.0..16.0).contains(&n).then_some(n as usize)
}

fn job(words: &[&str]) -> Option<Job> {
    let (steps, []) = words.as_chunks::<2>() else { return None };
    let step = |&[what, times]: &[&str; 2]| {
        let goal = match what {
            "bumper" => Goal::Bumper,
            "ramp" => Goal::Ramp,
            "bank" => Goal::Bank,
            "chop" => Goal::Chop,
            "geode" => Goal::Geode,
            "pinwheel" => Goal::Pinwheel,
            "dive" => Goal::Dive,
            _ => Goal::Hole(what.strip_prefix("hole")?.parse().ok()?),
        };
        Some((goal, times.parse().ok().filter(|&n| n > 0)?))
    };
    steps.iter().map(step).collect::<Option<Job>>().filter(|job| !job.is_empty())
}

impl Ramp {
    /// A smooth curve through every corner.
    fn through(climb: f64, corners: &[Point]) -> Option<Ramp> {
        const PIECES: usize = 24;
        let last = corners.len() - 1;
        let mut path = vec![corners[0]];
        for i in 0..last {
            let [a, b, c, d] = [corners[i.saturating_sub(1)], corners[i], corners[i + 1], corners[(i + 2).min(last)]];
            for n in 1..=PIECES {
                let t = n as f64 / PIECES as f64;
                let on = |a: f64, b: f64, c: f64, d: f64| {
                    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                };
                path.push((on(a.0, b.0, c.0, d.0), on(a.1, b.1, c.1, d.1)));
            }
        }
        let mut far = vec![0.0];
        for p in path.windows(2) {
            let (x, y) = less(p[1], p[0]);
            far.push(far[far.len() - 1] + x.hypot(y));
        }
        let ramp = Ramp { climb, path, far };
        // Two corners in the same place would leave it with no direction there.
        (climb < ramp.length() && ramp.far.windows(2).all(|f| f[1] > f[0])).then_some(ramp)
    }
    pub fn length(&self) -> f64 {
        self.far[self.far.len() - 1]
    }
    /// The point this far along, and which way it goes from there.
    pub fn at(&self, far: f64) -> (Point, Point) {
        let i = self.far.partition_point(|&f| f <= far).clamp(1, self.far.len() - 1);
        let (a, b) = (self.path[i - 1], self.path[i]);
        let length = self.far[i] - self.far[i - 1];
        let (dx, dy) = less(b, a);
        let way = (dx / length, dy / length);
        let past = far - self.far[i - 1];
        ((a.0 + way.0 * past, a.1 + way.1 * past), way)
    }
}

pub(crate) fn less(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

impl Shape {
    /// The nearest point on it.
    pub fn nearest(&self, p: Point) -> Point {
        match *self {
            Shape::Line(a, b) => {
                let (d, q) = (less(b, a), less(p, a));
                let along = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
                (a.0 + along * d.0, a.1 + along * d.1)
            }
            Shape::Arc(c, r, from, to) => {
                let d = less(p, c);
                let past = (d.1.atan2(d.0).to_degrees() - from).rem_euclid(360.0);
                let span = to - from;
                // Beyond its ends, whichever is closer.
                let angle = if past <= span {
                    from + past
                } else if past - span < 360.0 - past {
                    to
                } else {
                    from
                };
                let (sin, cos) = angle.to_radians().sin_cos();
                (c.0 + r * cos, c.1 + r * sin)
            }
        }
    }
}
