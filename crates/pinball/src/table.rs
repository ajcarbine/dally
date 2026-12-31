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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bumper {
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

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub walls: Vec<Shape>,
    /// A ball only goes through one to the left, facing from the first point to the second.
    pub gates: Vec<(Point, Point)>,
    pub bumpers: Vec<Bumper>,
    pub slings: Vec<Sling>,
    pub flippers: Vec<Flipper>,
    /// Where a ball waits to be launched.
    pub launch: Point,
}

impl Table {
    pub fn plain() -> &'static Table {
        static PLAIN: LazyLock<Table> = LazyLock::new(|| Table::parse(include_str!("tables/plain.txt")).expect("the tests read this file"));
        &PLAIN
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
        (!table.flippers.is_empty() && table.launch != (0.0, 0.0)).then_some(table)
    }

    /// Mirrored around `mirror`, if there is one.
    fn add(&mut self, word: &str, numbers: &[f64], mirror: Option<f64>) -> Option<()> {
        let flip = |x: f64| mirror.map_or(x, |m| 2.0 * m - x);
        let points = || numbers.as_chunks::<2>().0.iter().map(|&[x, y]| (flip(x), y)).collect::<Vec<Point>>();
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
            ("bumper", &[x, y, r]) if r > 0.0 => self.bumpers.push(Bumper { at: (flip(x), y), r }),
            ("sling", &[_, _, _, _, _, _]) => {
                let corners = points();
                self.slings.push(Sling([corners[0], corners[1], corners[2]]));
            }
            ("flipper", &[x, y]) => {
                let side = if mirror.is_some() { Side::Right } else { Side::Left };
                self.flippers.push(Flipper { side, at: (flip(x), y) });
            }
            ("launch", &[x, y]) if mirror.is_none() => self.launch = (x, y),
            _ => return None,
        }
        Some(())
    }
}

fn less(a: Point, b: Point) -> Point {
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
