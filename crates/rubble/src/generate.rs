//! Makes boards from a seed.
//!
//! A board starts as one of several styles, such as arches, waves, or a
//! creature. Each style places bricks by a simple rule and says which part of
//! the shape each belongs to. The parts get colors that go together, and the
//! tough bricks follow them too, so it all looks meant. Then a few bricks burst,
//! slide, or can't be broken. Each board is the best of several tries. A smaller
//! pattern goes above it, out of sight at first.

use crate::brick::{Brick, Kind};
use crate::game::{CELLS, HIDDEN, WIDTH};
use crate::layouts::{FRIEZES, LAYOUTS};
use crate::paint::Paint::{self, *};
use crate::paint::PALETTES;
use crate::sprites::{Sprite, BOATS, CLOUDS, PICTURES, SKY};
use dally_rng::Rng;

/// Rows a board can fill below the top, so there's room to come down.
pub const DEEPEST: usize = 9;
/// Rows a shape can fill. The one above it stays empty for the ball.
const TALL: usize = DEEPEST - 1;

pub type Bricks = [Option<Brick>; CELLS];

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub style: usize,
    pub bricks: Bricks,
    /// Each brick's color, by the cell it starts in. 0 where there's none.
    pub paints: [u8; CELLS],
}

/// A way to make a board.
pub struct Style {
    pub name: &'static str,
    /// How often it comes up, next to the others.
    often: usize,
    /// The best of this many is kept. More would favor the same few pictures.
    tries: usize,
    make: fn(&mut Rng) -> Canvas,
}

const fn style(name: &'static str, often: usize, tries: usize, make: fn(&mut Rng) -> Canvas) -> Style {
    Style { name, often, tries, make }
}

pub const STYLES: &[Style] = &[
    style("Frames", 8, 10, frames),
    style("Arches", 9, 10, arches),
    style("Bands", 8, 10, bands),
    style("Pillars", 7, 10, pillars),
    style("Chevrons", 5, 10, chevrons),
    style("Waves", 7, 10, waves),
    style("Quilt", 9, 10, quilt),
    style("Medallions", 6, 10, medallions),
    style("Creature", 12, 10, creature),
    style("Spiral", 4, 10, spiral),
    style("Pinwheel", 6, 10, pinwheel),
    style("Mountains", 4, 10, mountains),
    style("Boat", 5, 10, boat),
    style("Picture", 10, 1, picture),
    style("Drawn", 6, 1, drawn),
];

/// One brick, before it has a color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    /// The part of the shape it belongs to, as an index into the paints.
    part: u8,
    kind: Kind,
    hits: u8,
}

#[derive(Clone)]
pub struct Canvas {
    spots: [[Option<Spot>; WIDTH]; DEEPEST],
    paints: Vec<Paint>,
    /// Its tough bricks are already where they should be.
    toughened: bool,
    /// So is everything else.
    finished: bool,
}

/// The board for a seed. The same seed always gives the same one.
pub fn board(seed: u64) -> Board {
    let (style, mut rng) = begin(seed);
    board_of(style, &mut rng)
}

/// Which style a seed gives.
pub fn style_of(seed: u64) -> usize {
    begin(seed).0
}

fn begin(seed: u64) -> (usize, Rng) {
    let mut rng = Rng::new(seed);
    let mut at = rng.below(STYLES.iter().map(|s| s.often).sum());
    let style = STYLES.iter().position(|s| at.checked_sub(s.often).map(|left| at = left).is_none()).unwrap_or(0);
    (style, rng)
}

/// A board of one style.
pub fn board_of(style: usize, rng: &mut Rng) -> Board {
    let best = (0..STYLES[style].tries)
        .map(|_| {
            let mut canvas = (STYLES[style].make)(rng);
            canvas.finish(rng);
            (canvas.score() + rng.below(100) as f64 / 500.0, canvas)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("at least one try")
        .1;
    let mut bricks = [None; CELLS];
    let mut paints = [0; CELLS];
    for (r, c, spot) in best.all().map(|(r, c, s)| (r + HIDDEN, c, s)).chain(frieze(rng)) {
        bricks[r * WIDTH + c] = Some(Brick { kind: spot.kind, hits: spot.hits, holds: None });
        paints[r * WIDTH + c] = best.paints[spot.part as usize % best.paints.len()] as u8;
    }
    Board { style, bricks, paints }
}

/// The hidden rows: a small pattern in the board's own colors.
fn frieze(rng: &mut Rng) -> Vec<(usize, usize, Spot)> {
    let rows = pick(rng, FRIEZES);
    // One of its parts can be tough.
    let tough = b'a' + rng.below(4) as u8;
    let mut spots = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        for (c, k) in row.bytes().enumerate().filter(|(_, k)| *k != b'.') {
            let spot = match k {
                b'*' => Spot { part: 0, kind: Kind::Burst, hits: 1 },
                _ => Spot { part: k - b'a', kind: Kind::Plain, hits: 1 + (k == tough) as u8 },
            };
            spots.push((HIDDEN - rows.len() + r, c, spot));
        }
    }
    spots
}

impl Board {
    /// One drawn by hand, all in one color, with nothing hidden.
    pub fn drawn(layout: usize) -> Board {
        let mut bricks = [None; CELLS];
        for (r, row) in LAYOUTS[layout % LAYOUTS.len()].iter().enumerate() {
            for (c, k) in row.bytes().enumerate() {
                bricks[(HIDDEN + r) * WIDTH + c] = Brick::parse(k);
            }
        }
        Board { style: STYLES.len() - 1, bricks, paints: bricks.map(|b| b.map_or(0, |_| Teal as u8)) }
    }
}

fn pick<T: Copy>(rng: &mut Rng, from: &[T]) -> T {
    from[rng.below(from.len())]
}
/// True this often, out of 100.
fn chance(rng: &mut Rng, percent: usize) -> bool {
    rng.below(100) < percent
}
/// Columns from the middle: 0 for the two in the middle, and 4 at the walls.
fn across(c: usize) -> usize {
    if c < WIDTH / 2 { WIDTH / 2 - 1 - c } else { c - WIDTH / 2 }
}
/// Part of a recipe: a letter is a part, and anything else is a gap.
fn part(recipe: &str, i: usize) -> Option<u8> {
    recipe.as_bytes().get(i).filter(|k| k.is_ascii_lowercase()).map(|k| k - b'a')
}
/// The same, over and over.
fn repeat(recipe: &str, i: usize) -> Option<u8> {
    part(recipe, i % recipe.len())
}

impl Canvas {
    fn new(rng: &mut Rng) -> Canvas {
        let mut paints = pick(rng, PALETTES).to_vec();
        if chance(rng, 40) {
            paints.swap(0, 1);
        }
        Canvas { spots: [[None; WIDTH]; DEEPEST], paints, toughened: false, finished: false }
    }

    /// Fill a shape this many rows tall, by column and then row.
    fn shape(rng: &mut Rng, tall: usize, at: impl Fn(usize, usize) -> Option<u8>) -> Canvas {
        let mut canvas = Canvas::new(rng);
        for r in 0..tall.min(TALL) {
            for c in 0..WIDTH {
                canvas.put(r as i32, c as i32, at(c, r));
            }
        }
        canvas
    }

    /// Rows count from the top of the shape, not the board.
    fn put(&mut self, r: i32, c: i32, part: Option<u8>) {
        if (0..TALL as i32).contains(&r) && (0..WIDTH as i32).contains(&c) {
            self.spots[r as usize + 1][c as usize] = part.map(|part| Spot { part, kind: Kind::Plain, hits: 1 });
        }
    }

    /// `parts` says which part each letter is.
    fn stamp(&mut self, r: i32, c: i32, rows: &[&str], parts: [u8; 4], flip: bool) {
        for (i, row) in rows.iter().enumerate() {
            for (j, k) in row.bytes().enumerate().filter(|(_, k)| k.is_ascii_lowercase()) {
                let j = if flip { row.len() - 1 - j } else { j };
                self.put(r + i as i32, c + j as i32, Some(parts[(k - b'a') as usize]));
            }
        }
    }

    fn get(&self, r: i32, c: i32) -> Option<Spot> {
        *self.spots.get(usize::try_from(r).ok()?)?.get(usize::try_from(c).ok()?)?
    }
    fn all(&self) -> impl Iterator<Item = (usize, usize, Spot)> + '_ {
        let rows = self.spots.iter().enumerate();
        rows.flat_map(|(r, row)| row.iter().enumerate().filter_map(move |(c, s)| s.map(|s| (r, c, s))))
    }
    fn around(&self, r: usize, c: usize) -> usize {
        let near = (-1..=1).flat_map(|dr| (-1..=1).map(move |dc| (dr, dc))).filter(|&d| d != (0, 0));
        near.filter(|(dr, dc)| self.get(r as i32 + dr, c as i32 + dc).is_some()).count()
    }
    /// The rows that have bricks.
    fn extent(&self) -> (usize, usize) {
        let full = |r: &usize| self.spots[*r].iter().any(|s| s.is_some());
        ((0..DEEPEST).find(full).unwrap_or(0), (0..DEEPEST).rev().find(full).unwrap_or(0))
    }

    /// The cells that match this one, whichever ways the shape is symmetrical.
    fn matching(&self, r: usize, c: usize) -> Vec<(usize, usize)> {
        let (top, bottom) = self.extent();
        let ways: [fn(usize, usize, usize) -> (usize, usize); 3] =
            [|r, c, _| (r, WIDTH - 1 - c), |r, c, sum| (sum - r, c), |r, c, sum| (sum - r, WIDTH - 1 - c)];
        let mut cells = vec![(r, c)];
        for way in ways {
            let same = (top..=bottom).all(|r| {
                (0..WIDTH).all(|c| {
                    let (r2, c2) = way(r, c, top + bottom);
                    self.spots[r][c].map(|s| s.part) == self.spots[r2][c2].map(|s| s.part)
                })
            });
            let other = way(r, c, top + bottom);
            if same && !cells.contains(&other) {
                cells.push(other);
            }
        }
        cells
    }

    fn hits(&self) -> usize {
        self.all().filter(|s| s.2.kind != Kind::Solid).map(|s| s.2.hits as usize).sum()
    }

    /// Everything but the shape: which bricks are tough, burst, slide, or can't
    /// be broken.
    fn finish(&mut self, rng: &mut Rng) {
        if self.finished {
            return;
        }
        if !self.toughened {
            self.toughen(rng);
        }
        if chance(rng, 22) {
            self.harden(rng);
        }
        if chance(rng, 45) {
            self.arm(rng);
        }
        if chance(rng, 40) {
            self.slide(rng);
        }
    }

    /// Tough bricks follow the shape.
    fn toughen(&mut self, rng: &mut Rng) {
        let mut parts: Vec<(usize, u8)> = (0..self.paints.len() as u8)
            .map(|p| (self.all().filter(|s| s.2.part == p).count(), p))
            .filter(|&(n, _)| n > 0)
            .collect();
        parts.sort();
        let whole = self.clone();
        let mut set = |hits: u8, which: &dyn Fn(usize, usize, Spot) -> bool| {
            for (r, c, spot) in whole.all().filter(|&(r, c, s)| which(r, c, s)) {
                self.spots[r][c] = Some(Spot { hits, ..spot });
            }
        };
        let under = |r: usize, c: usize| (r + 1..DEEPEST).all(|r| whole.spots[r][c].is_none());
        match rng.below(10) {
            0 => {}
            // A hard underside.
            1 | 2 => set(2, &|r, c, _| under(r, c)),
            // A hard top.
            3 => set(2, &|r, c, _| (0..r).all(|r| whole.spots[r][c].is_none())),
            // One part is hard, and maybe another is harder.
            n => {
                let few: Vec<u8> = parts.iter().filter(|p| p.0 <= 26).map(|p| p.1).collect();
                if let Some(&first) = few.first() {
                    if few.len() > 1 && n > 5 {
                        set(2, &|_, _, s| s.part == few[1]);
                        set(3, &|_, _, s| s.part == first);
                    } else {
                        set(if n == 4 { 3 } else { 2 }, &|_, _, s| s.part == first);
                    }
                } else {
                    set(2, &|r, c, _| under(r, c));
                }
            }
        }
    }

    /// Swap a few bricks near an edge for ones that can't be broken.
    fn harden(&mut self, rng: &mut Rng) {
        let (_, bottom) = self.extent();
        let ends: Vec<(usize, usize)> = self
            .all()
            .filter(|&(r, c, _)| {
                let beside = [-1, 1].iter().filter(|d| self.get(r as i32, c as i32 + **d).is_some()).count();
                r + 1 >= bottom && beside <= 1
            })
            .map(|(r, c, _)| (r, c))
            .collect();
        if ends.is_empty() {
            return;
        }
        let (r, c) = pick(rng, &ends);
        let before = self.clone();
        for (r, c) in self.matching(r, c) {
            self.spots[r][c] = self.spots[r][c].map(|s| Spot { kind: Kind::Solid, hits: 1, ..s });
        }
        if !self.open() {
            *self = before;
        }
    }

    /// Put bursts where they reach the most.
    fn arm(&mut self, rng: &mut Rng) {
        let deep: Vec<(usize, usize)> = self
            .all()
            .filter(|&(r, c, s)| s.kind == Kind::Plain && self.around(r, c) >= 6)
            .map(|(r, c, _)| (r, c))
            .collect();
        if deep.is_empty() {
            return;
        }
        let (r, c) = pick(rng, &deep);
        for (r, c) in self.matching(r, c) {
            self.spots[r][c] = self.spots[r][c].map(|s| Spot { kind: Kind::Burst, hits: 1, ..s });
        }
    }

    /// Set something sliding in a gap that has room for it.
    fn slide(&mut self, rng: &mut Rng) {
        let (top, bottom) = self.extent();
        let mut gaps = Vec::new();
        for r in top + 1..bottom {
            let mut c = 0;
            while c < WIDTH {
                let room = (c..WIDTH).take_while(|&c| self.spots[r][c].is_none()).count();
                if room >= 4 {
                    gaps.push((r, c, room));
                }
                c += room + 1;
            }
        }
        if gaps.is_empty() {
            return;
        }
        let (r, c, room) = pick(rng, &gaps);
        let part = self.all().map(|s| s.2.part).max().unwrap_or(0);
        let mover = Some(Spot { part, kind: Kind::Mover, hits: if chance(rng, 25) { 2 } else { 1 } });
        if room >= 8 {
            self.spots[r][c + 1] = mover;
            self.spots[r][c + room - 2] = mover;
        } else {
            self.spots[r][c + room / 2] = mover;
        }
    }

    /// A ball can get to every brick from below, once those in its way are gone.
    fn open(&self) -> bool {
        let solid = |r: usize, c: usize| r < DEEPEST && self.spots[r][c].is_some_and(|s| s.kind == Kind::Solid);
        let mut reached = [[false; WIDTH]; DEEPEST + 1];
        let mut next = vec![(DEEPEST, 0)];
        while let Some((r, c)) = next.pop() {
            if solid(r, c) || std::mem::replace(&mut reached[r][c], true) {
                continue;
            }
            next.extend((r > 0).then(|| (r - 1, c)));
            next.extend((r < DEEPEST).then(|| (r + 1, c)));
            next.extend((c > 0).then(|| (r, c - 1)));
            next.extend((c + 1 < WIDTH).then(|| (r, c + 1)));
        }
        self.all().all(|(r, c, s)| s.kind == Kind::Solid || reached[r][c])
    }

    /// How good it looks, and how well it would play. Below 0 is bland or a slog.
    fn score(&self) -> f64 {
        let n = self.all().count();
        let hits = self.hits();
        let (top, bottom) = self.extent();
        let past = |v: usize, from: usize, to: usize| (from.saturating_sub(v) + v.saturating_sub(to)) as f64;
        let mut parts = [0; 8];
        for (_, _, s) in self.all() {
            parts[s.part as usize] += 1;
        }
        let colors = parts.iter().filter(|&&p| p > 0).count();
        let most = *parts.iter().max().unwrap_or(&0) as f64 / n.max(1) as f64;
        let strays = self.all().filter(|&(r, c, s)| s.kind != Kind::Mover && self.around(r, c) == 0).count();
        // Bricks with none of their own color beside them make noise.
        let beside = |r: usize, c: usize, part: u8| {
            let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter();
            near.filter(|(dr, dc)| self.get(r as i32 + dr, c as i32 + dc).is_some_and(|s| s.part == part)).count()
        };
        let alone = self.all().filter(|&(r, c, s)| s.kind != Kind::Mover && beside(r, c, s.part) == 0).count();
        let columns = (0..WIDTH).filter(|&c| (0..DEEPEST).any(|r| self.spots[r][c].is_some())).count();
        // Space inside the shape, for the ball to get into.
        let inside = (bottom - top + 1) * columns;
        let space = 1.0 - n as f64 / inside.max(1) as f64;
        let kinds = [Kind::Burst, Kind::Mover, Kind::Solid];
        let extras = kinds.iter().filter(|&&k| self.all().any(|s| s.2.kind == k)).count();
        let tough = self.all().any(|s| s.2.hits > 1);
        2.0 - past(n, 32, 60) * 0.1 - past(hits, 36, 84) * 0.08 - strays as f64 * 0.15
            - (alone as f64 / n.max(1) as f64 - 0.1).max(0.0) * 5.0
            - (most - 0.65).max(0.0) * 3.0
            - if colors < 2 { 2.0 } else { 0.0 }
            - (0.15 - space).max(0.0) * 4.0
            - past(columns, 8, 10) * 0.3
            - past(bottom - top + 1, 6, 9) * 0.3
            + [0.0, 0.3, 0.35, 0.1][extras]
            + if tough { 0.15 } else { 0.0 }
    }
}

/// Rings, one inside the next.
fn frames(rng: &mut Rng) -> Canvas {
    let tall = pick(rng, &[7, 8, 8]);
    let up = move |r: usize| (2 * r).abs_diff(tall - 1) / 2;
    let mut canvas = match rng.below(3) {
        0 => {
            let recipe = pick(rng, &["ab.c", "a.bc", "aa.b", "a.bb", "a.b.", "ab.."]);
            Canvas::shape(rng, tall, |c, r| part(recipe, (4 - across(c)).min(r).min(tall - 1 - r)))
        }
        1 => {
            let recipe = pick(rng, &["ab.cc", "aab.c", "a.b.c", "abcba", "ab..c", "abc.d", "aabbc"]);
            Canvas::shape(rng, tall, |c, r| part(recipe, 4usize.wrapping_sub(across(c) + up(r))))
        }
        _ => {
            let recipe = pick(rng, &["ab.c", "aab.", "a.bc", "abcd", "ab.d", "a.b."]);
            Canvas::shape(rng, tall, |c, r| {
                let (x, y) = ((across(c) as f64 + 0.5) / 5.0, (r as f64 + 0.5) / tall as f64 * 2.0 - 1.0);
                let from = x.hypot(y);
                (from < 1.05).then(|| part(recipe, ((1.05 - from) * 4.2) as usize)).flatten()
            })
        }
    };
    // Ways in.
    let (top, bottom) = canvas.extent();
    let doors: &[(usize, usize)] = match rng.below(4) {
        0 => &[],
        1 => &[(bottom, 0)],
        2 => &[(bottom, 0), (top, 0)],
        _ => &[(top + (bottom - top) / 2, 4), (bottom - (bottom - top) / 2, 4)],
    };
    for &(r, a) in doors {
        canvas.spots[r][WIDTH / 2 + a] = None;
        canvas.spots[r][WIDTH / 2 - 1 - a] = None;
    }
    canvas
}

/// Rainbows, and bowls.
fn arches(rng: &mut Rng) -> Canvas {
    let tall = pick(rng, &[7, 8]);
    let recipe = pick(rng, &["abc..", "aab..", "ab.c.", "abcd.", "a.b.c", "aabb.", "ab.cd"]);
    let (square, bowl, treasure) = (chance(rng, 25), chance(rng, 25), chance(rng, 40));
    let mut canvas = Canvas::shape(rng, tall, |c, r| {
        let up = if bowl { r } else { tall - 1 - r };
        let ring = if square {
            (4 - across(c)).min(tall - 1 - up)
        } else {
            let from = (across(c) as f64 + 0.5).hypot((up as f64 + 0.5) * 5.0 / tall as f64);
            if from > 5.15 { return None }
            (5.15 - from) as usize
        };
        part(recipe, ring)
    });
    if treasure && recipe.ends_with("..") {
        let row = if bowl { 0 } else { tall as i32 - 2 };
        for r in row..row + 2 {
            canvas.put(r, 4, Some(3));
            canvas.put(r, 5, Some(3));
        }
    }
    canvas
}

/// Rows, each with its own rhythm.
fn bands(rng: &mut Rng) -> Canvas {
    const RHYTHMS: &[[&str; 2]] = &[
        ["##########", "##.####.##"],
        ["###.##.###", "##.####.##"],
        ["##..##..##", "..##..##.."],
        [".########.", "##......##"],
        ["#.#.##.#.#", ".#.#..#.#."],
        ["#..####..#", ".##....##."],
        ["##########", "#..#..#..#"],
        ["##########", ".########."],
        ["##########", "..######.."],
        ["####..####", ".########."],
    ];
    let plan = pick(rng, &["aa.bb.aa", "a.b.a.b.", "ab.cc.ba", "aab.baa", "a.bb.cc", "abc.cba", "aa.b.cc", "ab.ab.ab", "abba.cc", "a.bcb.a"]);
    let [first, second] = pick(rng, RHYTHMS);
    let swap = chance(rng, 50);
    Canvas::shape(rng, plan.len(), |c, r| {
        let p = part(plan, r)?;
        let rhythm = if (p % 2 == 1) != swap { second } else { first };
        (rhythm.as_bytes()[c] == b'#').then_some(p)
    })
}

/// Columns of different heights, with caps.
fn pillars(rng: &mut Rng) -> Canvas {
    let plan = pick(rng, &["aa.bb", "a.bb.", "aab.c", "a.b.c", "ab.ba", "aa.b.", "aa.cc", "ab.c.", "a.aa."]);
    let (rise, low) = (rng.below(5), rng.below(3));
    let (cap, foot) = (chance(rng, 75), chance(rng, 40));
    let ends = |c: usize| {
        let h = across(c);
        let up = [0, h, 4 - h, (h / 2 % 2) * 2, h.div_ceil(2)][rise].min(4);
        let down = [0, h / 2, (4 - h) / 2][low];
        (up, TALL - 1 - down)
    };
    let mut canvas = Canvas::shape(rng, TALL, |c, r| {
        let (top, bottom) = ends(c);
        let p = part(plan, 4 - across(c)).filter(|_| (top..=bottom).contains(&r))?;
        Some(if (cap && r == top) || (foot && r == bottom) { 3 } else { p })
    });
    if cap && chance(rng, 60) {
        let hits = pick(rng, &[2, 3]);
        for s in canvas.spots.iter_mut().flatten().flatten().filter(|s| s.part == 3) {
            s.hits = hits;
        }
        canvas.toughened = true;
    }
    canvas
}

/// Stripes that rise to the middle, fall to it, or lean.
fn chevrons(rng: &mut Rng) -> Canvas {
    let recipe = pick(rng, &["aab.", "aabb.", "aabb..", "aaabb..", "aabbcc.", "aaa.bb.", "aabbcc..", "aa.", "aaab."]);
    let tall = pick(rng, &[7, 8]);
    let (bend, from, tail) = (rng.below(5), rng.below(recipe.len()), chance(rng, 80));
    Canvas::shape(rng, tall, |c, r| {
        let h = across(c);
        let lift = match bend {
            0 | 1 => h,
            2 | 3 => 4 - h,
            _ => c / 2,
        };
        // Its own stripes make the ends, rather than a straight cut.
        let ends = tail && bend < 4 && (r + 4 - lift < 2 || r + 4 - lift > tall + 1);
        if ends { None } else { repeat(recipe, r + 8 * recipe.len() - lift + from) }
    })
}

fn waves(rng: &mut Rng) -> Canvas {
    let recipe = pick(rng, &["aa.bb", "aab.cc", "aabbcc", "aa.bbc", "abc.cc", "aabb.cc", "aaabb", "aa.bb.cc", "abbcc"]);
    let turns = pick(rng, &[1.0, 1.0, 2.0]);
    let size = if turns == 1.0 { pick(rng, &[1.0, 1.4]) } else { 0.8 };
    let phase = pick(rng, &[0.0, 0.0, 0.5, 1.0, 1.0]) * std::f64::consts::PI;
    Canvas::shape(rng, TALL, |c, r| {
        let turn = (c as f64 - 4.5) / WIDTH as f64 * turns * std::f64::consts::TAU + phase;
        let lift = (size * turn.cos() + 1.0).round() as usize;
        r.checked_sub(lift).and_then(|i| part(recipe, i))
    })
}

/// The same pattern in all four corners, from a bit of arithmetic.
fn quilt(rng: &mut Rng) -> Canvas {
    let tall = pick(rng, &[7, 8]);
    let recipe = pick(rng, &["ab.", "aab.", "abc.", "a.b", "ab.c", "a.bc", "aab.c"]);
    let (rule, from) = (rng.below(7), rng.below(recipe.len()));
    let weave = rng.below(3);
    Canvas::shape(rng, tall, |c, r| {
        let (h, v) = (across(c), (2 * r).abs_diff(tall - 1) / 2);
        let i = match rule {
            0 => h + v,
            1 => h * v,
            2 => h ^ v,
            3 => h.abs_diff(v),
            4 => (h * h + v * v) / 2,
            _ => {
                // Plaid: stripes both ways, and another color where they cross.
                let (down, over) = ([1, 3, 0][weave] == h || [4, 1, 3][weave] == h, v % 2 == weave % 2);
                return match (down, over) {
                    (true, true) => Some(2),
                    (true, false) => Some(1),
                    (false, true) => Some(0),
                    _ => None,
                };
            }
        };
        repeat(recipe, i + from)
    })
}

/// A few copies of something small.
fn medallions(rng: &mut Rng) -> Canvas {
    const SMALL: &[&[&str]] = &[
        &[".aa.", "abba", ".aa."],
        &["aaaa", "a..a", "aaaa"],
        &["a..a", ".bb.", "a..a"],
        &["aaaa", "abba", "aaaa"],
        &[".bb.", "aaaa", ".bb."],
        &["abba", "b..b", "abba"],
        &[".aa.", "aaaa", ".bb."],
    ];
    const LARGE: &[&[&str]] = &[
        &[".aa.", "abba", "abba", ".aa."],
        &["aaaa", "a.ba", "ab.a", "aaaa"],
        &["aaaa", "abba", "abba", "aaaa"],
        &["b..b", ".aa.", ".aa.", "b..b"],
        &[".aa.", "aaaa", ".bb.", ".bb."],
    ];
    let mut canvas = Canvas::new(rng);
    let (one, two) = ([0, 1, 1, 1], [2, 3, 3, 3]);
    match rng.below(3) {
        0 => {
            // Four in the corners, and one between them.
            let small = pick(rng, SMALL);
            for (r, c) in [(0, 0), (0, 6), (5, 0), (5, 6)] {
                canvas.stamp(r, c, small, one, false);
            }
            let middle: &[&str] = pick(rng, &[&["aaaa", "aaaa"], &[".aa.", "aaaa", "aaaa", ".aa."], &["aaaaaa", "aaaaaa"]]);
            canvas.stamp((8 - middle.len() as i32) / 2, (10 - middle[0].len() as i32) / 2, middle, two, false);
        }
        1 => {
            // Three, in a triangle either way up.
            let large = pick(rng, LARGE);
            let up = chance(rng, 50);
            let (pair, single) = if up { (4, 0) } else { (0, 4) };
            canvas.stamp(pair, 0, large, one, false);
            canvas.stamp(pair, 6, large, one, false);
            canvas.stamp(single, 3, large, two, false);
        }
        _ => {
            // Two by two, in two colors.
            let large = pick(rng, LARGE);
            for (r, c, parts) in [(0, 0, one), (0, 6, two), (4, 0, two), (4, 6, one)] {
                canvas.stamp(r, c, large, parts, false);
            }
        }
    }
    canvas
}

/// Something with eyes. Half of it is put together from parts, and the other
/// half is its reflection.
fn creature(rng: &mut Rng) -> Canvas {
    // How far each row reaches from the middle.
    let body: [usize; 6] = pick(rng, &[
        [3, 4, 5, 5, 4, 3],
        [4, 5, 5, 5, 5, 4],
        [3, 5, 5, 4, 3, 2],
        [2, 4, 5, 5, 5, 5],
        [5, 5, 4, 4, 4, 5],
        [3, 4, 4, 4, 4, 3],
    ]);
    // On top and underneath, as columns from the middle in each row.
    const TOPS: &[&[&[usize]]] = &[&[&[3], &[2]], &[&[4], &[3, 4]], &[&[2, 3]], &[&[0]], &[&[1], &[0, 1]], &[&[4]]];
    let top = pick(rng, TOPS);
    let feet: &[usize] = pick(rng, &[&[1], &[2], &[0, 2], &[1, 3], &[2, 3], &[3]]);
    let tall = (TALL - 1 - top.len()).min(body.len());
    let first = top.len();
    let (eye, tall_eyes, lit) = (pick(rng, &[1, 1, 2]), chance(rng, 40), chance(rng, 35));
    let mouth = rng.below(5);
    let coat = rng.below(5);
    Canvas::shape(rng, first + tall + 1, |c, r| {
        let h = across(c);
        if r < first {
            return top[r].contains(&h).then_some(if coat == 1 { 0 } else { 2 });
        }
        let r = r - first;
        if r == tall {
            return feet.contains(&h).then_some(2);
        }
        let reach = body[r];
        if h >= reach {
            return None;
        }
        if h == eye && (r == 1 || (tall_eyes && r == 2)) {
            return (lit && r == 2).then_some(3);
        }
        let low = r + 2 == tall;
        let gap = match mouth {
            0 => low && h <= 1,
            1 => low && h % 2 == 0 && h < 4,
            2 => (low && h <= 1) || (r + 3 == tall && h == 2 && !(eye == 2 && tall_eyes)),
            3 => low && h == 0,
            _ => false,
        };
        if gap {
            return None;
        }
        Some(match coat {
            0 => (r >= 3 && h <= 1) as u8,
            1 => (h + 1 == reach || r == 0 || r + 1 == tall) as u8,
            2 => (r % 2) as u8,
            3 => (r >= tall / 2) as u8,
            _ => (h + 1 == reach) as u8,
        })
    })
}

/// One long wall that winds inward.
fn spiral(rng: &mut Rng) -> Canvas {
    let (tall, flip, over) = (pick(rng, &[7, 8]), chance(rng, 50), chance(rng, 50));
    let by_length = chance(rng, 50);
    let mut path = vec![(0i32, 0i32)];
    let (mut r, mut c) = (0, 0);
    // Each side in turn, shorter by the wall and the gap beside it.
    let (mut wide, mut high) = (WIDTH as i32 - 1, tall as i32 - 1);
    for side in 0.. {
        let (dr, dc) = [(0, 1), (1, 0), (0, -1), (-1, 0)][side % 4];
        let length = if side % 2 == 0 { wide } else { high };
        if length < 1 {
            break;
        }
        for _ in 0..length {
            (r, c) = (r + dr, c + dc);
            path.push((r, c));
        }
        if side > 0 && side % 2 == 0 {
            high -= 2;
        }
        if side % 2 == 1 {
            wide -= 2;
        }
        if side == 1 {
            wide += 2;
        }
    }
    let mut canvas = Canvas::new(rng);
    let n = path.len();
    for (i, (r, c)) in path.into_iter().enumerate() {
        let p = if by_length { i * 4 / n } else { i / 3 % 2 };
        let (r, c) = (if over { tall as i32 - 1 - r } else { r }, if flip { WIDTH as i32 - 1 - c } else { c });
        canvas.put(r, c, Some(p as u8));
    }
    canvas
}

/// Four arms around the middle, the same after half a turn.
fn pinwheel(rng: &mut Rng) -> Canvas {
    let (thick, side, flip) = (pick(rng, &[1, 2, 2]), pick(rng, &[1, 2, 2, 3]), chance(rng, 50));
    let gap = pick(rng, &[0, 1]);
    let core = rng.below(3);
    Canvas::shape(rng, TALL, |c, r| {
        let c = if flip { WIDTH - 1 - c } else { c };
        let (up, down, left, right) = (r, TALL - 1 - r, c, WIDTH - 1 - c);
        if up < thick && right >= side + gap {
            return Some(0);
        }
        if right < side && down >= thick + gap {
            return Some(1);
        }
        if down < thick && left >= side + gap {
            return Some(0);
        }
        if left < side && up >= thick + gap {
            return Some(1);
        }
        let (h, v) = (across(c), up.min(down));
        if v < thick + 1 || left.min(right) < side + 1 {
            return None;
        }
        match core {
            0 => Some(2),
            1 => (h + 3 - v.min(3) < 3).then_some(if h + 3 - v.min(3) == 0 { 3 } else { 2 }),
            _ => Some(if (c < WIDTH / 2) == (r < TALL / 2) { 2 } else { 3 }),
        }
    })
}

/// Mountains, with something in the sky.
fn mountains(rng: &mut Rng) -> Canvas {
    let mut canvas = Canvas::new(rng);
    let sky = pick(rng, SKY);
    let right = chance(rng, 50);
    canvas.paints = pick(rng, &[
        &[Pine, Teal, Gold, Azure] as &[Paint],
        &[Indigo, Plum, Gold, Berry],
        &[Moss, Pine, Rust, Slate],
        &[Plum, Berry, Gold, Rust],
        &[Indigo, Azure, Berry, Slate],
    ])
    .to_vec();
    let far = if right { 1 + rng.below(3) } else { 6 + rng.below(3) };
    let near = if right { 6 + rng.below(3) } else { 1 + rng.below(3) };
    let snow = chance(rng, 60);
    for c in 0..WIDTH {
        let (back, front) = (7i32 - far.abs_diff(c) as i32, 4i32 - (near.abs_diff(c) as i32) / 2);
        for up in 0..back.max(front) {
            let p = if up < front { 0 } else if snow && up >= 5 { 3 } else { 1 };
            canvas.put(TALL as i32 - 1 - up, c as i32, Some(p));
        }
    }
    let c = if right { 10 - sky[0].len() as i32 - rng.below(2) as i32 } else { rng.below(2) as i32 };
    if (0..sky.len()).all(|r| (0..sky[0].len()).all(|x| canvas.get(r as i32 + 1, c + x as i32).is_none())) {
        canvas.stamp(0, c, sky, [2, 2, 2, 2], false);
    }
    canvas
}

/// A boat under the sun, or a cloud.
fn boat(rng: &mut Rng) -> Canvas {
    let mut canvas = Canvas::new(rng);
    let flip = chance(rng, 50);
    let left = |c: i32, wide: usize| if flip { WIDTH as i32 - wide as i32 - c } else { c };
    // The sea, two for the sails, the hull, the sun, and a cloud.
    canvas.paints = pick(rng, &[
        [Azure, Berry, Gold, Rust, Gold, Slate],
        [Teal, Indigo, Berry, Rust, Gold, Slate],
        [Indigo, Teal, Moss, Rust, Gold, Slate],
        [Teal, Plum, Slate, Indigo, Rust, Azure],
        [Azure, Moss, Gold, Indigo, Berry, Slate],
    ])
    .to_vec();
    let boat = pick(rng, BOATS);
    let along = rng.below(2) as i32;
    canvas.stamp(7 - boat.len() as i32, left(along, 6), boat, [1, 2, 3, 3], flip);
    let (sky, row, part) = if chance(rng, 60) { (pick(rng, SKY), 0, 4) } else { (pick(rng, CLOUDS), 1, 5) };
    canvas.stamp(row, left(10 - sky[0].len() as i32, sky[0].len()), sky, [part; 4], flip);
    let shift = rng.below(3);
    for c in 0..WIDTH {
        canvas.put(7, c as i32, Some(0));
        if !(c + shift).is_multiple_of(3) && canvas.get(7, c as i32).is_none() {
            canvas.put(6, c as i32, Some(0));
        }
    }
    canvas
}

fn picture(rng: &mut Rng) -> Canvas {
    let Sprite { rows, paints } = &PICTURES[rng.below(PICTURES.len())];
    let mut canvas = Canvas::new(rng);
    canvas.paints = pick(rng, paints).to_vec();
    canvas.stamp(0, 0, rows, [0, 1, 2, 3], chance(rng, 50));
    canvas
}

/// One of the boards drawn by hand, colored by row, by ring, or by how tough it is.
fn drawn(rng: &mut Rng) -> Canvas {
    let board = Board::drawn(rng.below(LAYOUTS.len()));
    let mut canvas = Canvas::new(rng);
    let scheme = rng.below(4);
    for (cell, brick) in board.bricks.iter().enumerate() {
        let Some(Brick { kind, hits, .. }) = *brick else { continue };
        let (r, c) = (cell / WIDTH - HIDDEN, cell % WIDTH);
        let part = match scheme {
            0 => hits - 1,
            1 => (r / 2 % 4) as u8,
            2 => (across(c) / 2) as u8,
            _ => ((across(c) + r) / 2 % 3) as u8,
        };
        canvas.spots[r][c] = Some(Spot { part, kind, hits });
    }
    canvas.finished = true;
    canvas
}
