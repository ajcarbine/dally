//! Playable game state: unlimited undo and redo, hints, and a way back to
//! where the board could still be cleared. Nothing here keeps score.

use crate::deal::{deal, kind, Level, FACES, KINDS};
use crate::shape::{shapes, Shape, Spot};
use crate::solver::{solve, Outcome};
use crate::stack::{Pair, Stack, Tiles, MAX};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// How many pairings the solver tries before it gives up.
pub const LIMIT: usize = 20_000;

#[derive(Clone, Debug)]
pub struct Game {
    /// The name of its shape.
    shape: String,
    level: Level,
    stack: Stack,
    faces: Vec<u8>,
    kinds: Vec<usize>,
    left: Tiles,
    undo: Vec<Pair>,
    redo: Vec<Pair>,
    /// The latest point we know can be cleared, as a number of moves made, and
    /// the moves that do it from there. The deal itself always can be.
    known: usize,
    plan: Vec<Pair>,
}

impl Game {
    /// A level the shape has too many tiles for becomes the lowest it can have.
    pub fn new(shape: &Shape, level: Level, seed: u64) -> Self {
        let stack = Stack::new(&shape.spots);
        let level = level.max(Level::lowest(shape.spots.len()));
        let (faces, plan) = deal(&stack, level, &mut Rng::new(seed));
        Self::start(shape.name.clone(), level, stack, faces, plan)
    }

    fn start(shape: String, level: Level, stack: Stack, faces: Vec<u8>, plan: Vec<Pair>) -> Self {
        let kinds = faces.iter().map(|&f| kind(f)).collect();
        let left = Tiles::all(faces.len());
        Game { shape, level, stack, faces, kinds, left, undo: Vec::new(), redo: Vec::new(), known: 0, plan }
    }

    /// Its place in `shapes()`, if it's still there.
    pub fn shape(&self) -> Option<usize> {
        shapes().iter().position(|s| s.name == self.shape)
    }
    pub fn level(&self) -> Level {
        self.level
    }
    pub fn spots(&self) -> &[Spot] {
        self.stack.spots()
    }
    pub fn faces(&self) -> &[u8] {
        &self.faces
    }
    pub fn left(&self) -> &Tiles {
        &self.left
    }
    pub fn free(&self) -> Tiles {
        self.stack.free_tiles(&self.left)
    }
    pub fn won(&self) -> bool {
        self.left.is_empty()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn matches(&self, a: usize, b: usize) -> bool {
        a != b && a < self.kinds.len() && b < self.kinds.len() && self.kinds[a] == self.kinds[b]
    }

    /// Every pair that can go now.
    pub fn moves(&self) -> Vec<Pair> {
        let free: Vec<usize> = self.free().iter().collect();
        let mates = |(n, &a): (usize, &usize)| {
            free[n + 1..].iter().filter(move |&&b| self.matches(a, b)).map(move |&b| Pair::new(a, b)).collect::<Vec<_>>()
        };
        free.iter().enumerate().flat_map(mates).collect()
    }

    /// Tiles are left, and no two of them can go.
    pub fn stuck(&self) -> bool {
        !self.won() && self.moves().is_empty()
    }

    fn legal(&self, pair: Pair) -> bool {
        let [a, b] = pair.tiles();
        self.matches(a, b) && [a, b].iter().all(|&i| self.left.has(i) && self.stack.free(i, &self.left))
    }

    fn step(&mut self, pair: Pair) -> bool {
        if !self.legal(pair) {
            return false;
        }
        // Taking a pair sooner than planned leaves the rest of the plan good.
        if self.known == self.undo.len()
            && let Some(at) = self.plan.iter().position(|&p| p == pair)
        {
            self.plan.remove(at);
            self.known += 1;
        }
        pair.tiles().into_iter().for_each(|i| self.left.remove(i));
        self.undo.push(pair);
        true
    }

    /// Take two free tiles that match.
    pub fn play(&mut self, a: usize, b: usize) -> bool {
        let ok = self.matches(a, b) && self.step(Pair::new(a, b));
        if ok {
            self.redo.clear();
        }
        ok
    }

    pub fn undo(&mut self) -> bool {
        let Some(pair) = self.undo.pop() else { return false };
        pair.tiles().into_iter().for_each(|i| self.left.add(i));
        self.redo.push(pair);
        if self.known > self.undo.len() {
            self.known -= 1;
            self.plan.insert(0, pair);
        }
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(pair) = self.redo.pop() else { return false };
        self.step(pair)
    }

    /// Back to the deal. Redo plays it all again.
    pub fn restart(&mut self) -> bool {
        self.rewind_to(0)
    }

    fn rewind_to(&mut self, moves: usize) -> bool {
        let any = self.undo.len() > moves;
        while self.undo.len() > moves {
            self.undo();
        }
        any
    }

    fn solve(&self, left: Tiles) -> Option<Vec<Pair>> {
        match solve(&self.stack, &self.kinds, left, LIMIT) {
            Outcome::Clears(plan) => Some(plan),
            Outcome::Stuck | Outcome::Unknown => None,
        }
    }

    /// The next pair of a way to clear the board, or `None` if we can't find
    /// one from here.
    pub fn hint(&mut self) -> Option<Pair> {
        if self.known < self.undo.len() {
            self.plan = self.solve(self.left)?;
            self.known = self.undo.len();
        }
        self.plan.first().copied()
    }

    /// Go back to the latest point the board can be cleared from. Once it
    /// can't be, it stays that way, so halving the gap finds the turning point.
    pub fn rewind(&mut self) -> bool {
        let mut lost = self.undo.len();
        while self.known + 1 < lost {
            let mid = (self.known + lost) / 2;
            let mut left = self.left;
            self.undo[mid..].iter().flat_map(|p| p.tiles()).for_each(|i| left.add(i));
            match self.solve(left) {
                Some(plan) => (self.known, self.plan) = (mid, plan),
                None => lost = mid,
            }
        }
        self.rewind_to(self.known)
    }

    /// Compact binary snapshot, undo history included. It has every tile's
    /// place, so a change to a shape never spoils a game in progress.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level as u8, self.shape.len() as u8];
        out.extend(self.shape.bytes());
        out.push(self.faces.len() as u8);
        out.extend(self.spots().iter().flat_map(|s| [s.x, s.y, s.z]));
        out.extend(&self.faces);
        out.push(self.known as u8);
        for pairs in [&self.undo, &self.redo, &self.plan] {
            out.push(pairs.len() as u8);
            out.extend(pairs.iter().flat_map(|p| [p.0, p.1]));
        }
        out
    }

    /// Restore from `save` output by playing it through. `None` if the data
    /// is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        if r.byte()? != SAVE_VERSION {
            return None;
        }
        let level = Level::from_u8(r.byte()?)?;
        let name = r.byte()? as usize;
        let shape = String::from_utf8(r.take(name)?.to_vec()).ok()?;
        let n = r.byte()? as usize;
        let spots: Vec<Spot> = r.take(3 * n)?.chunks(3).map(|s| Spot { x: s[0], y: s[1], z: s[2] }).collect();
        let faces = r.take(n)?.to_vec();
        if n > MAX || spots.iter().any(|s| s.x.max(s.y).max(s.z) > 200) || faces.iter().any(|&f| f >= FACES) {
            return None;
        }
        let mut counts = [0; KINDS];
        faces.iter().for_each(|&f| counts[kind(f)] += 1);
        if !counts.iter().all(|c| matches!(c, 0 | 2 | 4)) {
            return None;
        }
        let known = r.byte()? as usize;
        let (done, redo, plan) = (r.pairs()?, r.pairs()?, r.pairs()?);
        if !r.0.is_empty() || known > done.len() {
            return None;
        }

        let mut game = Self::start(shape, level, Stack::new(&spots), faces, Vec::new());
        let mut anchor = game.clone();
        for (k, &pair) in done.iter().enumerate() {
            if !game.step(pair) {
                return None;
            }
            if k + 1 == known {
                anchor = game.clone();
            }
        }
        if !plan.iter().all(|&p| anchor.step(p)) || !anchor.won() {
            return None;
        }
        let mut ahead = game.clone();
        if !redo.iter().rev().all(|&p| ahead.step(p)) {
            return None;
        }
        Some(Game { redo, known, plan, ..game })
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn pairs(&mut self) -> Option<Vec<Pair>> {
        let n = self.byte()? as usize;
        Some(self.take(2 * n)?.chunks(2).map(|b| Pair(b[0], b[1])).collect())
    }
}
