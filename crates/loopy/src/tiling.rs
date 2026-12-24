//! The patterns a board can be cut from, as polygons.
//!
//! Only arithmetic and square roots are used, never sines or cosines, since those
//! aren't rounded the same everywhere and a saved board has to come back the same.

use dally_rng::Rng;
use std::collections::{HashMap, HashSet};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

pub const fn p(x: f64, y: f64) -> P {
    P { x, y }
}

impl Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        p(self.x + o.x, self.y + o.y)
    }
}
impl Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        p(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for P {
    type Output = P;
    fn mul(self, k: f64) -> P {
        p(self.x * k, self.y * k)
    }
}
impl P {
    /// Turned by the angle of `by`, which has length 1.
    fn turn(self, by: P) -> P {
        p(self.x * by.x - self.y * by.y, self.x * by.y + self.y * by.x)
    }
    pub fn cross(self, o: P) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn far(self, o: P) -> f64 {
        let d = self - o;
        (d.x * d.x + d.y * d.y).sqrt()
    }
}

pub type Poly = Vec<P>;

pub fn area(poly: &[P]) -> f64 {
    (0..poly.len()).map(|i| poly[i].cross(poly[(i + 1) % poly.len()])).sum::<f64>() / 2.0
}

/// The average of the corners.
pub fn middle(poly: &[P]) -> P {
    poly.iter().fold(p(0.0, 0.0), |s, &q| s + q) * (1.0 / poly.len() as f64)
}

/// The original's board types, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Squares,
    Triangular,
    Honeycomb,
    SnubSquare,
    Cairo,
    GreatHexagonal,
    Octagonal,
    Kites,
    Floret,
    Dodecagonal,
    GreatDodecagonal,
    PenroseKites,
    PenroseRhombs,
    GreatGreatDodecagonal,
    Kagome,
    CompassDodecagonal,
    Hats,
    Spectres,
}

pub const KINDS: [Kind; 18] = [
    Kind::Squares,
    Kind::Triangular,
    Kind::Honeycomb,
    Kind::SnubSquare,
    Kind::Cairo,
    Kind::GreatHexagonal,
    Kind::Octagonal,
    Kind::Kites,
    Kind::Floret,
    Kind::Dodecagonal,
    Kind::GreatDodecagonal,
    Kind::PenroseKites,
    Kind::PenroseRhombs,
    Kind::GreatGreatDodecagonal,
    Kind::Kagome,
    Kind::CompassDodecagonal,
    Kind::Hats,
    Kind::Spectres,
];

impl Kind {
    pub fn from_u8(kind: u8) -> Option<Self> {
        KINDS.get(kind as usize).copied()
    }
    /// It never repeats, so there's a different board wherever it's cut from.
    pub fn aperiodic(self) -> bool {
        matches!(self, Kind::PenroseKites | Kind::PenroseRhombs | Kind::Hats | Kind::Spectres)
    }
}

/// `k` twelfths of a half turn: 15 degrees each.
fn unit(k: usize) -> P {
    let (r2, r3, r6) = (2f64.sqrt(), 3f64.sqrt(), 6f64.sqrt());
    let quarter = [(1.0, 0.0), ((r6 + r2) / 4.0, (r6 - r2) / 4.0), (r3 / 2.0, 0.5), (r2 / 2.0, r2 / 2.0), (0.5, r3 / 2.0), ((r6 - r2) / 4.0, (r6 + r2) / 4.0)];
    let (x, y) = quarter[k % 6];
    match k / 6 % 4 {
        0 => p(x, y),
        1 => p(-y, x),
        2 => p(-x, -y),
        _ => p(y, -x),
    }
}

/// The regular polygon with `n` sides on the left of the edge from `a` to `b`.
fn regular(a: P, b: P, n: usize) -> Poly {
    let mut out = vec![a];
    let (mut at, mut step) = (b, b - a);
    for _ in 1..n {
        out.push(at);
        step = step.turn(unit(24 / n));
        at = at + step;
    }
    out
}

/// The regular polygon on the outside of a polygon's edge `i`.
fn on(poly: &Poly, i: usize, n: usize) -> Poly {
    regular(poly[(i + 1) % poly.len()], poly[i], n)
}

/// For patterns that repeat: the two steps they repeat by, and one of each polygon.
fn cell(kind: Kind) -> Option<([P; 2], Vec<Poly>)> {
    let r3 = 3f64.sqrt();
    let first = |n| regular(p(0.0, 0.0), p(1.0, 0.0), n);
    let square = |l: f64| [p(l, 0.0), p(0.0, l)];
    let hexagonal = |l: f64| [unit(2) * l, unit(6) * l];
    Some(match kind {
        Kind::Squares => (square(1.0), vec![first(4)]),
        Kind::Triangular => ([unit(0), unit(4)], vec![first(3), on(&first(3), 1, 3)]),
        Kind::Honeycomb => ([p(r3, 0.0), p(r3 / 2.0, 1.5)], vec![regular(p(0.0, 0.0), unit(2), 6)]),
        Kind::SnubSquare => {
            let s = regular(p(0.0, 0.0), unit(1), 4);
            let mut cell: Vec<Poly> = (0..4).map(|i| on(&s, i, 3)).collect();
            cell.push(on(&cell[0], 2, 4));
            cell.push(s);
            (square(2.0 * unit(1).x), cell)
        }
        Kind::Cairo => {
            // The pentagons around each short edge. Those edges lie on a square lattice, and
            // turn a quarter from one to the next.
            let (l, t) = (1.8, 0.5 - r3 / 6.0);
            let house = [p(-t, 0.0), p(t, 0.0), p(0.5, 0.5), p(0.0, 1.0 - t), p(-0.5, 0.5)];
            let turned = |k: usize, at: P| house.iter().map(|q| (q.turn(unit(6 * k)) + at) * l).collect();
            let (a, b) = (p(0.0, 0.0), p(1.0, 0.0));
            ([p(l, l), p(l, -l)], vec![turned(0, a), turned(2, a), turned(1, b), turned(3, b)])
        }
        Kind::GreatHexagonal => {
            let h = first(6);
            let s: Vec<Poly> = (1..4).map(|i| on(&h, i, 4)).collect();
            let t = [on(&s[1], 1, 3), on(&s[1], 3, 3)];
            (hexagonal(1.0 + r3), [vec![h], s, t.to_vec()].concat())
        }
        Kind::Octagonal => (square(1.0 + 2f64.sqrt()), vec![first(8), on(&first(8), 1, 4)]),
        Kind::Kites => {
            let l = 1.5;
            let kite = [p(0.0, 0.0), unit(2) * (r3 / 2.0), unit(4), unit(6) * (r3 / 2.0)];
            let cell = (0..6).map(|k| kite.iter().map(|q| q.turn(unit(4 * k)) * l).collect()).collect();
            (hexagonal(l * r3), cell)
        }
        Kind::Floret => {
            let petal = [p(0.0, 0.0), unit(0) * 2.0, unit(0) * 2.0 + unit(4), unit(0) * 2.0 + unit(4) + unit(8), unit(4) * 2.0];
            let cell = (0..6).map(|k| petal.iter().map(|q| q.turn(unit(4 * k))).collect()).collect();
            let a = unit(0) * 5.0 - unit(4);
            ([a, a.turn(unit(4))], cell)
        }
        Kind::Dodecagonal => {
            let d = first(12);
            (hexagonal(2.0 + r3), vec![on(&d, 1, 3), on(&d, 3, 3), d])
        }
        Kind::GreatDodecagonal => {
            let d = first(12);
            let mut cell: Vec<Poly> = (0..5).map(|i| on(&d, i, if i % 2 == 0 { 4 } else { 6 })).collect();
            cell.push(d);
            (hexagonal(3.0 + r3), cell)
        }
        Kind::GreatGreatDodecagonal => {
            let d = first(12);
            let s: Vec<Poly> = (0..6).map(|i| on(&d, 2 * i + 1, 4)).collect();
            let t = [on(&s[0], 2, 3), on(&s[1], 2, 3)];
            let h: Vec<Poly> = (0..3).map(|i| on(&d, 2 * i, 6)).collect();
            (hexagonal(2.0 + 2.0 * r3), [vec![d], s, t.to_vec(), h].concat())
        }
        Kind::Kagome => ([unit(0) * 2.0, unit(4) * 2.0], vec![first(6), on(&first(6), 0, 3), on(&first(6), 1, 3)]),
        Kind::CompassDodecagonal => {
            let d = first(12);
            let t = on(&d, 1, 3);
            let s = on(&t, 2, 4);
            let points: Vec<Poly> = (1..4).map(|i| on(&s, i, 3)).collect();
            (square(2.0 + r3), [vec![d, t, s], points].concat())
        }
        _ => return None,
    })
}

/// A window onto a pattern, with its middle at `at`.
struct Window {
    at: P,
    w: f64,
    h: f64,
}

impl Window {
    /// How far outside a point is, or less than 0 inside.
    fn outside(&self, q: P) -> f64 {
        ((q.x - self.at.x).abs() - self.w / 2.0).max((q.y - self.at.y).abs() - self.h / 2.0)
    }
    /// The whole polygon is inside, or just its middle, for shapes that would leave deep gaps.
    fn holds(&self, poly: &[P], whole: bool) -> bool {
        if whole { poly.iter().all(|&q| self.outside(q) < 1e-6) } else { self.outside(middle(poly)) < 0.0 }
    }
}

/// Every polygon of the pattern that fits in a window this size. `patch` picks where,
/// for a pattern that never repeats.
pub fn cut(kind: Kind, w: f64, h: f64, patch: u16) -> Vec<Poly> {
    let mut rng = Rng::new(patch as u64);
    let (window, mut all) = match kind {
        Kind::PenroseKites | Kind::PenroseRhombs => penrose(kind, w, h, &mut rng),
        Kind::Hats => hats(w, h, &mut rng),
        Kind::Spectres => spectres(w, h, &mut rng),
        _ => {
            let ([a, b], polys) = cell(kind).expect("the rest repeat");
            // Squares fill the window from a corner. The others have a polygon in the middle.
            let big = polys.iter().max_by(|p, q| area(p).total_cmp(&area(q))).expect("a cell has polygons");
            let at = match kind {
                Kind::Squares => p(w / 2.0, h / 2.0),
                Kind::Kites | Kind::Floret => p(0.0, 0.0),
                _ => middle(big),
            };
            let window = Window { at, w, h };
            let reach = ((w + h) / a.cross(b).abs().sqrt()) as i32 + 3;
            let mut all = Vec::new();
            for i in -reach..=reach {
                for j in -reach..=reach {
                    let by = a * i as f64 + b * j as f64;
                    all.extend(polys.iter().map(|poly| poly.iter().map(|&q| q + by).collect::<Poly>()));
                }
            }
            (window, all)
        }
    };
    let whole = !matches!(kind, Kind::Hats | Kind::Spectres);
    all.retain(|poly| window.holds(poly, whole));
    for poly in &mut all {
        for q in poly.iter_mut() {
            *q = *q - window.at;
        }
        if area(poly) < 0.0 {
            poly.reverse();
        }
    }
    all
}

/* ---------- Penrose ---------- */

/// Half a rhomb, as a triangle cut along `b` to `c`. `fat` says which of the two shapes.
type Half = (bool, P, P, P);

/// Halves of rhombs, each cut into smaller ones over and over, then put back together.
fn penrose(kind: Kind, w: f64, h: f64, rng: &mut Rng) -> (Window, Vec<Poly>) {
    let gold = (1.0 + 5f64.sqrt()) / 2.0;
    let toward = |a: P, b: P| a + (b - a) * (1.0 / gold);
    // A tenth of a turn.
    let tenth = p(gold / 2.0, (1.0 - gold * gold / 4.0).sqrt());
    let depth = 8;
    let edge = if kind == Kind::PenroseRhombs { 1.1 } else { 1.45 };
    let size = (0..depth).fold(edge, |s, _| s * gold);
    // Somewhere in the wheel that's clear of its edge.
    let spread = |rng: &mut Rng| (rng.below(2001) as f64 / 1000.0 - 1.0) * size * 0.35;
    let window = Window { at: p(spread(rng), spread(rng)), w, h };
    let mut spokes = vec![p(size, 0.0)];
    for i in 0..9 {
        spokes.push(spokes[i].turn(tenth));
    }
    let mut halves: Vec<Half> = (0..10)
        .map(|i| {
            let (a, b) = (spokes[i], spokes[(i + 1) % 10]);
            let (a, b) = if i % 2 == 0 { (a, b) } else { (b, a) };
            (false, p(0.0, 0.0), a, b)
        })
        .collect();
    for _ in 0..depth {
        halves = halves
            .into_iter()
            .flat_map(|(fat, a, b, c)| {
                if fat {
                    let (q, r) = (toward(b, a), toward(b, c));
                    vec![(true, r, c, a), (true, q, r, b), (false, r, q, a)]
                } else {
                    let q = toward(a, b);
                    vec![(false, c, q, b), (true, q, c, a)]
                }
            })
            .filter(|&(_, a, b, c)| window.outside(a) < a.far(b).max(b.far(c)) + 0.5)
            .collect();
    }
    if kind == Kind::PenroseKites {
        // The same halves make kites and darts. A thin one is half a kite, and a fat one is
        // half a kite and half a dart. These are cut along `b` to `c` too.
        halves = halves
            .into_iter()
            .flat_map(|(fat, a, b, c)| {
                let r = toward(b, c);
                if fat { vec![(false, r, b, a), (true, a, r, c)] } else { vec![(false, c, a, b)] }
            })
            .collect();
    }
    // Each half shares the side it's cut along with the other half of its tile.
    let mut tiles = Vec::new();
    for (i, &(fat, a, b, c)) in halves.iter().enumerate() {
        for &(other, a2, b2, c2) in &halves[i + 1..] {
            if fat == other && b.far(b2) < 1e-6 && c.far(c2) < 1e-6 {
                tiles.push(vec![b, a, c, a2]);
            }
        }
    }
    (window, tiles)
}

/* ---------- Hats ---------- */

/// Points on a grid of triangles, as steps along two of its lines.
type Hex = (i32, i32);

/// One of the six kites in a hexagon: its middle, and which kite.
type Kite = (Hex, usize);

/// The corners of a hat. Its longest side is two edges, since other hats meet the middle of it.
const HAT: [Hex; 14] =
    [(0, 0), (-1, -1), (0, -2), (1, -2), (2, -2), (2, -1), (4, -2), (5, -1), (4, 0), (3, 0), (2, 2), (0, 3), (0, 2), (-1, 2)];

const fn sixth((x, y): Hex) -> Hex {
    (-y, x + y)
}

fn hat_kites(outline: &[Hex]) -> Vec<Kite> {
    // Hats are made of kites, six to a hexagon. Test each one nearby.
    let mut out = Vec::new();
    let flat = |(x, y): Hex| p(x as f64 + y as f64 / 2.0, y as f64 * 3f64.sqrt() / 2.0);
    let poly: Poly = outline.iter().map(|&q| flat(q)).collect();
    for i in -4..=4 {
        for j in -4..=4 {
            let center = (2 * i + 4 * j, 2 * i - 2 * j);
            let mut corner = (2, 0);
            for k in 0..6 {
                let q = flat(center) + flat(corner) * 0.6;
                if inside(&poly, q) {
                    out.push((center, k));
                }
                corner = sixth(corner);
            }
        }
    }
    out
}

pub fn inside(poly: &[P], q: P) -> bool {
    let mut odd = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// Hats, fitted one at a time wherever there are the fewest ways to.
fn hats(w: f64, h: f64, rng: &mut Rng) -> (Window, Vec<Poly>) {
    let l = 1.1;
    let flat = |(x, y): Hex| p(x as f64 + y as f64 / 2.0, y as f64 * 3f64.sqrt() / 2.0) * l;
    let window = Window { at: p(0.0, 0.0), w, h };

    // The twelve ways to lay a hat: turned, and turned over.
    let mut ways: Vec<(Vec<Hex>, Vec<Kite>)> = Vec::new();
    for over in [false, true] {
        let mut outline: Vec<Hex> = HAT.iter().map(|&(x, y)| if over { (x + y, -y) } else { (x, y) }).collect();
        for _ in 0..6 {
            ways.push((outline.clone(), hat_kites(&outline)));
            outline = outline.into_iter().map(sixth).collect();
        }
    }
    // Every kite the board needs covered, by its place in the list.
    let mut need: Vec<Kite> = Vec::new();
    let reach = ((w + h) / 2.0) as i32 + 2;
    for i in -reach..=reach {
        for j in -reach..=reach {
            let center = (2 * i + 4 * j, 2 * i - 2 * j);
            let mut corner = (2, 0);
            for k in 0..6 {
                if window.outside(flat(center) + flat(corner) * 0.6) < 0.0 {
                    need.push((center, k));
                }
                corner = sixth(corner);
            }
        }
    }
    let index: HashMap<Kite, usize> = need.iter().enumerate().map(|(i, &k)| (k, i)).collect();
    // Every way to cover each of them, once over: the way, and where.
    let covers: Vec<(usize, Hex)> = {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for &((x, y), k) in &need {
            for (n, (_, kites)) in ways.iter().enumerate() {
                for &((cx, cy), _) in kites.iter().filter(|kite| kite.1 == k) {
                    if seen.insert((n, (x - cx, y - cy))) {
                        out.push((n, (x - cx, y - cy)));
                    }
                }
            }
        }
        out
    };
    // Kites past the window matter too: hats mustn't overlap there either.
    let mut all = index.clone();
    let kites_of: Vec<Vec<usize>> = covers
        .iter()
        .map(|&(n, (x, y))| {
            let place = |&((cx, cy), k): &Kite| ((cx + x, cy + y), k);
            let number = |kite| {
                let next = all.len();
                *all.entry(kite).or_insert(next)
            };
            ways[n].1.iter().map(place).map(number).collect()
        })
        .collect();
    let mut on_kite: Vec<Vec<usize>> = vec![Vec::new(); all.len()];
    for (c, kites) in kites_of.iter().enumerate() {
        for &k in kites {
            on_kite[k].push(c);
        }
    }
    loop {
        let mut fit = Fit { 
            kites_of: &kites_of,
            on_kite: &on_kite,
            need: need.len(),
            blocked: vec![0; covers.len()],
            left: on_kite.iter().map(Vec::len).collect(),
            covered: vec![false; all.len()],
            placed: Vec::new(),
            tries: 4000,
        };
        if fit.search(rng) {
            let lay = |&c: &usize| {
                let (n, (x, y)) = covers[c];
                ways[n].0.iter().map(|&(a, b)| flat((a + x, b + y))).collect()
            };
            return (window, fit.placed.iter().map(lay).collect());
        }
    }
}

struct Fit<'a> {
    kites_of: &'a [Vec<usize>],
    on_kite: &'a [Vec<usize>],
    /// Kites below this have to be covered.
    need: usize,
    /// How many of each placement's kites are taken.
    blocked: Vec<u8>,
    /// How many placements could still cover each kite.
    left: Vec<usize>,
    covered: Vec<bool>,
    placed: Vec<usize>,
    tries: usize,
}

impl Fit<'_> {
    fn place(&mut self, c: usize) {
        for &k in &self.kites_of[c] {
            self.covered[k] = true;
            for &other in &self.on_kite[k] {
                self.blocked[other] += 1;
                if self.blocked[other] == 1 {
                    self.kites_of[other].iter().for_each(|&j| self.left[j] -= 1);
                }
            }
        }
        self.placed.push(c);
    }
    fn lift(&mut self, c: usize) {
        for &k in &self.kites_of[c] {
            self.covered[k] = false;
            for &other in &self.on_kite[k] {
                self.blocked[other] -= 1;
                if self.blocked[other] == 0 {
                    self.kites_of[other].iter().for_each(|&j| self.left[j] += 1);
                }
            }
        }
        self.placed.pop();
    }
    fn search(&mut self, rng: &mut Rng) -> bool {
        let Some(kite) = (0..self.need).filter(|&k| !self.covered[k]).min_by_key(|&k| self.left[k]) else { return true };
        let mut ways: Vec<usize> = self.on_kite[kite].iter().copied().filter(|&c| self.blocked[c] == 0).collect();
        while !ways.is_empty() {
            if self.tries == 0 {
                return false;
            }
            self.tries -= 1;
            let c = ways.swap_remove(rng.below(ways.len()));
            self.place(c);
            if self.search(rng) {
                return true;
            }
            self.lift(c);
        }
        false
    }
}

/* ---------- Spectres ---------- */

/// A turn, maybe turned over first, then a move.
#[derive(Clone, Copy)]
struct Lay {
    over: bool,
    turn: usize,
    by: P,
}

impl Lay {
    fn put(self, q: P) -> P {
        let q = if self.over { p(-q.x, q.y) } else { q };
        q.turn(unit(self.turn)) + self.by
    }
    /// `first`, then this.
    fn after(self, first: Lay) -> Lay {
        // Turning over reverses the turns before it.
        let turn = if self.over { 24 - first.turn } else { first.turn };
        Lay { over: self.over != first.over, turn: (self.turn + turn) % 24, by: self.put(first.by) }
    }
}

/// Spectres come in clusters that group into bigger clusters of nine kinds, which group the
/// same way. The kinds and the table are from "A chiral aperiodic monotile", by David Smith,
/// Joseph Samuel Myers, Craig S. Kaplan, and Chaim Goodman-Strauss. The first is a pair.
const PAIR: usize = 0;
const NONE: usize = 9;
const CLUSTERS: [[usize; 8]; 9] = [
    [5, 1, NONE, 2, 6, 4, 7, 0],
    [4, 1, 4, 7, 6, 5, 7, 0],
    [8, 1, 5, 7, 6, 5, 7, 0],
    [8, 1, 4, 7, 6, 5, 7, 0],
    [8, 1, 5, 7, 6, 8, 7, 0],
    [8, 1, 4, 7, 6, 8, 7, 0],
    [4, 1, 4, 7, 6, 5, 3, 0],
    [8, 1, 8, 7, 6, 5, 7, 0],
    [8, 1, 8, 7, 6, 8, 7, 0],
];

fn spectres(w: f64, h: f64, rng: &mut Rng) -> (Window, Vec<Poly>) {
    // Fourteen sides, each turned from the last by one of these.
    let mut outline = vec![p(0.0, 0.0)];
    for turn in [0, 20, 2, 6, 0, 4, 10, 14, 8, 12, 12, 16, 22] {
        outline.push(outline[outline.len() - 1] + unit(turn));
    }
    let still = Lay { over: false, turn: 0, by: p(0.0, 0.0) };
    let mut corners = [outline[3], outline[5], outline[7], outline[11]];
    let mut clusters: Vec<Vec<Lay>> = vec![vec![still]; 9];
    clusters[PAIR].push(Lay { over: false, turn: 2, by: outline[8] });
    for _ in 0..4 {
        // Where the eight go: each has a corner on a corner of the one before.
        let mut places = vec![still];
        let mut turn = 0;
        for (by, from, to) in [(4, 3, 1), (0, 2, 0), (4, 3, 1), (4, 3, 1), (0, 2, 0), (4, 3, 1), (16, 3, 3)] {
            turn = (turn + by) % 24;
            let last = places[places.len() - 1];
            let here = Lay { over: false, turn, by: p(0.0, 0.0) };
            places.push(Lay { by: last.put(corners[from]) - here.put(corners[to]), ..here });
        }
        let flip = Lay { over: true, ..still };
        let places: Vec<Lay> = places.into_iter().map(|l| flip.after(l)).collect();
        clusters = CLUSTERS
            .iter()
            .map(|kinds| {
                let filled = kinds.iter().zip(&places).filter(|(k, _)| **k != NONE);
                filled.flat_map(|(&k, &place)| clusters[k].iter().map(move |&l| place.after(l))).collect()
            })
            .collect();
        corners = [places[6].put(corners[2]), places[5].put(corners[1]), places[3].put(corners[2]), places[0].put(corners[1])];
    }
    let tiles: Vec<Poly> = clusters[1].iter().map(|l| outline.iter().map(|&q| l.put(q)).collect()).collect();
    loop {
        // Anywhere that's covered right out to the window's edge.
        let window = Window { at: tiles[rng.below(tiles.len())][0], w, h };
        let near: Vec<Poly> = tiles.iter().filter(|t| window.outside(t[0]) < 5.0).cloned().collect();
        let steps = 24;
        let covered = (0..=steps).all(|i| {
            let t = i as f64 / steps as f64 - 0.5;
            let rim = [p(t * w, -h / 2.0), p(t * w, h / 2.0), p(-w / 2.0, t * h), p(w / 2.0, t * h)];
            rim.iter().all(|&q| near.iter().any(|tile| inside(tile, window.at + q)))
        });
        if covered {
            return (window, near);
        }
    }
}
