//! Solves the way a person would, easiest reasons first, and never guesses.
//!
//! Most of it is one idea, used at every number and every dot. Go around it, keeping
//! track of which pairs of neighboring edges are still possible, and rule out whatever can't
//! be part of any way around. At a dot, two edges are drawn or none. At a face, as many as its
//! number. What's ruled out at one corner then helps with the faces and dots it touches.

use crate::grid::Grid;

/// What an edge is so far.
pub const OPEN: u8 = 0;
pub const LINE: u8 = 1;
pub const NONE: u8 = 2;

/// Easiest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Reason {
    /// A number has all its lines, or needs every edge that's left.
    Number = 0,
    /// At a dot, the loop goes through already, has one way on, or has no way out.
    Dot = 1,
    /// It would close the loop before everything's on it.
    Loop = 2,
    /// Every way to finish one number has this in common.
    Cell = 3,
    /// The same, for numbers that touch.
    Pair = 4,
    /// A loop has an inside and an outside, and it's known which are on either side.
    Side = 5,
    /// Any number of numbers, and sides, together.
    Chain = 6,
}

pub const REASONS: [Reason; 7] =
    [Reason::Number, Reason::Dot, Reason::Loop, Reason::Cell, Reason::Pair, Reason::Side, Reason::Chain];

/// The hardest reason a puzzle needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// One number or dot at a time, and not closing the loop early.
    Easy = 0,
    /// Also numbers that touch, together.
    Medium = 1,
    /// Also longer chains, and what's inside the loop.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
    fn hardest(self) -> Reason {
        match self {
            Level::Easy => Reason::Cell,
            Level::Medium => Reason::Pair,
            Level::Hard => Reason::Chain,
        }
    }
}

/// Edges that follow together, with what each has to be, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub edges: Vec<(usize, u8)>,
    pub reason: Reason,
    /// The faces it follows from. For `Side`, those crossed on the way from one side of the
    /// edge to the other, and off the board may be one of them.
    pub faces: Vec<usize>,
    pub dot: Option<usize>,
}

/// Off, on, or either, as a set.
const OFF: u8 = 1;
const ON: u8 = 2;
const EITHER: u8 = OFF | ON;
/// Every pair of off and on, as a set. Bit `a + 2 * b` is `a` for the first edge and `b` next.
const ANY: u8 = 0b1111;
const ALIKE: u8 = 0b1001;
const DIFFERENT: u8 = 0b0110;

/// Go around `n` edges in a ring, where each may be off or on, each pair in a row may only be
/// so many ways, and how many are on has to be one of `counts`. Rules out what can't be part
/// of any way around. `joints[i]` is between the edge before `i` and edge `i`.
#[allow(clippy::needless_range_loop)] // the letters match the description
fn ring(edges: &mut [u8], joints: &mut [u8], counts: u32) {
    let n = edges.len();
    let (mut keep, mut keep_joints) = ([0u8; 24], [0u8; 24]);
    for first in 0..2 {
        if edges[0] & (1 << first) == 0 {
            continue;
        }
        // Sets of how many are on from edge 0 up to here, and from here to the end.
        let mut to = [[0u32; 2]; 24];
        let mut from = [[0u32; 2]; 24];
        to[0][first] = 1 << first;
        for i in 1..n {
            for b in 0..2 {
                if edges[i] & (1 << b) != 0 {
                    for a in 0..2 {
                        if joints[i] & (1 << (a + 2 * b)) != 0 {
                            to[i][b] |= to[i - 1][a] << b;
                        }
                    }
                }
            }
        }
        for a in 0..2 {
            from[n - 1][a] = (joints[0] >> (a + 2 * first) & 1) as u32;
        }
        for i in (1..n).rev() {
            for b in 0..2 {
                if edges[i] & (1 << b) != 0 {
                    for a in 0..2 {
                        if joints[i] & (1 << (a + 2 * b)) != 0 {
                            from[i - 1][a] |= from[i][b] << b;
                        }
                    }
                }
            }
        }
        let meets = |to: u32, from: u32| (0..n + 1).any(|k| from >> k & 1 != 0 && (to << k) & counts != 0);
        for i in 0..n {
            for b in 0..2 {
                if to[i][b] != 0 && meets(to[i][b], from[i][b]) {
                    keep[i] |= 1 << b;
                    if i == n - 1 {
                        keep_joints[0] |= 1 << (b + 2 * first);
                    }
                }
                for a in 0..2 {
                    let bit = 1 << (a + 2 * b);
                    if i > 0 && edges[i] & (1 << b) != 0 && joints[i] & bit != 0 && meets(to[i - 1][a] << b, from[i][b]) {
                        keep_joints[i] |= bit;
                    }
                }
            }
        }
    }
    edges.copy_from_slice(&keep[..n]);
    joints.copy_from_slice(&keep_joints[..n]);
}

/// Which faces are on the same side of the loop as each other, and which aren't.
#[derive(Clone)]
struct Sides {
    /// Another face of the group, and whether it's on the other side.
    up: Vec<(usize, bool)>,
}

impl Sides {
    fn new(faces: usize) -> Self {
        Sides { up: (0..faces).map(|f| (f, false)).collect() }
    }
    fn find(&mut self, f: usize) -> (usize, bool) {
        let (up, other) = self.up[f];
        if up == f {
            return (f, false);
        }
        let (top, flip) = self.find(up);
        self.up[f] = (top, other != flip);
        self.up[f]
    }
    /// Whether two faces are on different sides, if that's known.
    fn apart(&mut self, f: usize, g: usize) -> Option<bool> {
        let ((a, x), (b, y)) = (self.find(f), self.find(g));
        (a == b).then_some(x != y)
    }
    /// Returns whether that was news.
    fn join(&mut self, f: usize, g: usize, apart: bool) -> bool {
        let ((a, x), (b, y)) = (self.find(f), self.find(g));
        if a != b {
            self.up[a] = (b, (x != y) != apart);
        }
        a != b
    }
}

/// What's been ruled out so far, at the edges and at the corners.
struct Known {
    edges: Vec<u8>,
    corners: Vec<u8>,
}

/// A number, or `None` for a face without one.
pub type Clue = Option<u8>;

pub struct Solver<'a> {
    grid: &'a Grid,
    /// For each corner, where to find it: its dot, and its place in that dot's face, if any.
    dot_of: Vec<usize>,
}

impl<'a> Solver<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        let mut dot_of = vec![0; grid.corners.len()];
        for (d, dot) in grid.dots.iter().enumerate() {
            dot.corners.iter().for_each(|&c| dot_of[c] = d);
        }
        Solver { grid, dot_of }
    }

    fn count(&self, state: &[u8], edges: &[usize], what: u8) -> usize {
        edges.iter().filter(|&&e| state[e] == what).count()
    }
    fn open(&self, state: &[u8], edges: &[usize], what: u8) -> Vec<(usize, u8)> {
        edges.iter().filter(|&&e| state[e] == OPEN).map(|&e| (e, what)).collect()
    }

    fn number(&self, clues: &[Clue], state: &[u8], f: usize) -> Option<Step> {
        let edges = &self.grid.faces[f].edges;
        let clue = clues[f]? as usize;
        let (lines, open) = (self.count(state, edges, LINE), self.count(state, edges, OPEN));
        let what = if open == 0 {
            return None;
        } else if lines == clue {
            NONE
        } else if lines + open == clue {
            LINE
        } else {
            return None;
        };
        Some(Step { edges: self.open(state, edges, what), reason: Reason::Number, faces: vec![f], dot: None })
    }

    fn dot(&self, state: &[u8], d: usize) -> Option<Step> {
        let edges = &self.grid.dots[d].edges;
        let what = match (self.count(state, edges, LINE), self.count(state, edges, OPEN)) {
            (_, 0) => return None,
            (2, _) | (0, 1) => NONE,
            (1, 1) => LINE,
            _ => return None,
        };
        Some(Step { edges: self.open(state, edges, what), reason: Reason::Dot, faces: Vec::new(), dot: Some(d) })
    }

    /// Edges that would close a loop with something left out.
    fn loops(&self, clues: &[Clue], state: &[u8]) -> Vec<Step> {
        let grid = self.grid;
        let step = |e: usize| Step { edges: vec![(e, NONE)], reason: Reason::Loop, faces: Vec::new(), dot: None };
        let mut up: Vec<usize> = (0..grid.dots.len()).collect();
        fn top(up: &mut [usize], mut d: usize) -> usize {
            while up[d] != d {
                up[d] = up[up[d]];
                d = up[d];
            }
            d
        }
        let mut closed = false;
        let mut lines = 0;
        for (_, edge) in grid.edges.iter().enumerate().filter(|(e, _)| state[*e] == LINE) {
            lines += 1;
            let [a, b] = edge.dots.map(|d| top(&mut up, d));
            closed |= a == b;
            up[a] = b;
        }
        let open = (0..state.len()).filter(|&e| state[e] == OPEN);
        if closed {
            return open.map(step).collect();
        }
        // Closing it is right only if that finishes the puzzle.
        let mut long = vec![0; grid.dots.len()];
        for e in (0..state.len()).filter(|&e| state[e] == LINE) {
            long[top(&mut up, grid.edges[e].dots[0])] += 1;
        }
        let short: Vec<usize> = (0..clues.len())
            .filter(|&f| clues[f].is_some_and(|c| c as usize != self.count(state, &grid.faces[f].edges, LINE)))
            .collect();
        open.filter(|&e| {
            let [a, b] = grid.edges[e].dots.map(|d| top(&mut up, d));
            let finishes = || {
                long[a] == lines
                    && short.iter().all(|&f| {
                        let edges = &grid.faces[f].edges;
                        edges.contains(&e) && clues[f].map(usize::from) == Some(self.count(state, edges, LINE) + 1)
                    })
            };
            a == b && !finishes()
        })
        .map(step)
        .collect()
    }

    fn known(&self, state: &[u8]) -> Known {
        let edges = state.iter().map(|&s| if s == OPEN { EITHER } else if s == LINE { ON } else { OFF }).collect();
        Known { edges, corners: vec![ANY; self.grid.corners.len()] }
    }

    /// Go around a dot or a face. Returns which places in its ring changed.
    fn around(&self, known: &mut Known, edges: &[usize], corners: &[usize], counts: u32) -> u32 {
        let n = edges.len();
        let (mut a, mut j) = ([0u8; 24], [0u8; 24]);
        for i in 0..n {
            a[i] = known.edges[edges[i]];
            j[i] = known.corners[corners[i]];
        }
        let (was_a, was_j) = (a, j);
        ring(&mut a[..n], &mut j[..n], counts);
        let mut changed = 0;
        for i in 0..n {
            if a[i] != was_a[i] {
                known.edges[edges[i]] = a[i];
                changed |= 1 << i;
            }
            if j[i] != was_j[i] {
                known.corners[corners[i]] = j[i];
                changed |= 1 << i;
            }
        }
        changed
    }

    fn around_dot(&self, known: &mut Known, d: usize) -> u32 {
        let dot = &self.grid.dots[d];
        self.around(known, &dot.edges, &dot.corners, 0b101)
    }

    /// The corners go the same way around a face as around a dot, but each is kept with its
    /// two edges in the face's order, so a dot reads it the other way around.
    fn around_face(&self, known: &mut Known, f: usize, clue: u8) -> u32 {
        let face = &self.grid.faces[f];
        for &c in &face.corners {
            known.corners[c] = swap(known.corners[c]);
        }
        let changed = self.around(known, &face.edges, &face.corners, 1 << clue);
        for &c in &face.corners {
            known.corners[c] = swap(known.corners[c]);
        }
        changed
    }

    /// Every edge that `known` settles and `state` doesn't have.
    fn news(&self, known: &Known, state: &[u8]) -> Vec<(usize, u8)> {
        let settled = |e: usize| match known.edges[e] {
            OFF => Some((e, NONE)),
            ON => Some((e, LINE)),
            _ => None,
        };
        (0..state.len()).filter(|&e| state[e] == OPEN).filter_map(settled).collect()
    }

    /// Around every dot, then every number, `rounds` times.
    fn touching(&self, clues: &[Clue], state: &[u8], rounds: usize, faces: &[usize]) -> Known {
        let mut known = self.known(state);
        for round in 0..rounds {
            if round == 0 || faces.len() > 1 {
                for d in 0..self.grid.dots.len() {
                    self.around_dot(&mut known, d);
                }
            }
            for &f in faces {
                if let Some(clue) = clues[f] {
                    self.around_face(&mut known, f, clue);
                }
            }
        }
        known
    }

    fn sides(&self, state: &[u8]) -> Sides {
        let mut sides = Sides::new(self.grid.faces.len() + 1);
        for (e, edge) in self.grid.edges.iter().enumerate().filter(|(e, _)| state[*e] != OPEN) {
            sides.join(edge.faces[0], edge.faces[1], state[e] == LINE);
        }
        sides
    }

    /// Everything that follows from these numbers together, and from the sides of the loop.
    fn chain(&self, clues: &[Clue], state: &[u8], faces: &[usize]) -> Known {
        let grid = self.grid;
        let mut known = self.known(state);
        let mut sides = self.sides(state);
        let mut used = vec![false; grid.faces.len()];
        faces.iter().filter(|&&f| clues[f].is_some()).for_each(|&f| used[f] = true);
        let mut dots: Vec<bool> = vec![true; grid.dots.len()];
        let mut nums = used.clone();
        loop {
            let mut busy = false;
            for d in 0..grid.dots.len() {
                if std::mem::take(&mut dots[d]) {
                    let changed = self.around_dot(&mut known, d);
                    busy |= changed != 0;
                    for (i, &e) in grid.dots[d].edges.iter().enumerate().filter(|(i, _)| changed >> i & 1 != 0) {
                        let corner = grid.corners[grid.dots[d].corners[i]].face;
                        for f in grid.edges[e].faces.into_iter().chain([corner]).filter(|&f| f < used.len() && used[f]) {
                            nums[f] = true;
                        }
                        grid.edges[e].dots.iter().for_each(|&d| dots[d] = true);
                    }
                }
            }
            for f in 0..grid.faces.len() {
                if std::mem::take(&mut nums[f]) {
                    let changed = self.around_face(&mut known, f, clues[f].expect("it's a number"));
                    busy |= changed != 0;
                    let face = &grid.faces[f];
                    let touched = face.edges.iter().enumerate().filter(|(i, _)| changed >> i & 1 != 0);
                    for (_, &e) in touched {
                        grid.edges[e].dots.iter().for_each(|&d| dots[d] = true);
                        grid.edges[e].faces.iter().filter(|&&f| f < used.len() && used[f]).for_each(|&f| nums[f] = true);
                    }
                }
            }
            if busy {
                continue;
            }
            // Only once the rest has settled, since it looks at everything.
            for (c, corner) in grid.corners.iter().enumerate() {
                let [a, b] = corner.edges;
                let across = |e: usize| {
                    let [f, g] = grid.edges[e].faces;
                    if f == corner.face { g } else { f }
                };
                let (f, g) = (across(a), across(b));
                match known.corners[c] {
                    m if m & !ALIKE == 0 => busy |= sides.join(f, g, false),
                    m if m & !DIFFERENT == 0 => busy |= sides.join(f, g, true),
                    _ => {}
                }
            }
            for (e, edge) in grid.edges.iter().enumerate() {
                match known.edges[e] {
                    OFF => busy |= sides.join(edge.faces[0], edge.faces[1], false),
                    ON => busy |= sides.join(edge.faces[0], edge.faces[1], true),
                    EITHER => {
                        if let Some(apart) = sides.apart(edge.faces[0], edge.faces[1]) {
                            known.edges[e] = if apart { ON } else { OFF };
                            busy = true;
                            edge.dots.iter().for_each(|&d| dots[d] = true);
                            edge.faces.iter().filter(|&&f| f < used.len() && used[f]).for_each(|&f| nums[f] = true);
                        }
                    }
                    _ => {}
                }
            }
            for (c, corner) in grid.corners.iter().enumerate() {
                let [a, b] = corner.edges;
                let across = |e: usize| {
                    let [f, g] = grid.edges[e].faces;
                    if f == corner.face { g } else { f }
                };
                if let Some(apart) = sides.apart(across(a), across(b)) {
                    let fits = known.corners[c] & if apart { DIFFERENT } else { ALIKE };
                    if fits != known.corners[c] {
                        known.corners[c] = fits;
                        busy = true;
                        dots[self.dot_of[c]] = true;
                        if corner.face < used.len() && used[corner.face] {
                            nums[corner.face] = true;
                        }
                    }
                }
            }
            if !busy {
                return known;
            }
        }
    }

    fn side_edges(&self, state: &[u8]) -> Vec<(usize, u8)> {
        let mut sides = self.sides(state);
        let edges = self.grid.edges.iter().enumerate().filter(|(e, _)| state[*e] == OPEN);
        edges.filter_map(|(e, edge)| Some((e, if sides.apart(edge.faces[0], edge.faces[1])? { LINE } else { NONE }))).collect()
    }

    /// The loop is closed, and every number has its lines.
    pub fn finished(&self, clues: &[Clue], state: &[u8]) -> bool {
        let lines: Vec<usize> = (0..state.len()).filter(|&e| state[e] == LINE).collect();
        let Some(&start) = lines.first() else { return false };
        let even = self.grid.dots.iter().all(|d| matches!(self.count(state, &d.edges, LINE), 0 | 2));
        let right = (0..clues.len()).all(|f| clues[f].is_none_or(|c| c as usize == self.count(state, &self.grid.faces[f].edges, LINE)));
        if !even || !right {
            return false;
        }
        // One loop, not several: follow it all the way around.
        let (mut e, mut d, mut long) = (start, self.grid.edges[start].dots[0], 0);
        loop {
            long += 1;
            let [a, b] = self.grid.edges[e].dots;
            d = if d == a { b } else { a };
            match self.grid.dots[d].edges.iter().find(|&&o| o != e && state[o] == LINE) {
                Some(&next) if next != start => e = next,
                _ => return long == lines.len(),
            }
        }
    }

    /// Fill in all that follows at this level. Returns whether that finishes the loop.
    pub fn solve(&self, clues: &[Clue], state: &mut [u8], level: Level) -> bool {
        let grid = self.grid;
        let hardest = level.hardest();
        let all: Vec<usize> = (0..grid.faces.len()).filter(|&f| clues[f].is_some()).collect();
        // Only look again at what's changed.
        let mut dots: Vec<usize> = (0..grid.dots.len()).collect();
        let mut faces = all.clone();
        loop {
            let mut set: Vec<(usize, u8)> = Vec::new();
            if let Some(f) = faces.pop() {
                set.extend(self.number(clues, state, f).into_iter().flat_map(|s| s.edges));
            } else if let Some(d) = dots.pop() {
                set.extend(self.dot(state, d).into_iter().flat_map(|s| s.edges));
            } else {
                for reason in REASONS.into_iter().skip(2).filter(|&r| r <= hardest) {
                    set = match reason {
                        Reason::Loop => self.loops(clues, state).into_iter().flat_map(|s| s.edges).collect(),
                        // One round is part of the next, and of the chain.
                        Reason::Cell if hardest == Reason::Cell => self.news(&self.touching(clues, state, 1, &all), state),
                        Reason::Pair if hardest == Reason::Pair => self.news(&self.touching(clues, state, 2, &all), state),
                        Reason::Side if hardest >= Reason::Side => self.side_edges(state),
                        Reason::Chain => self.news(&self.chain(clues, state, &all), state),
                        _ => continue,
                    };
                    if !set.is_empty() {
                        break;
                    }
                }
                if set.is_empty() {
                    return self.finished(clues, state);
                }
            }
            for (e, what) in set {
                state[e] = what;
                dots.extend(grid.edges[e].dots);
                faces.extend(grid.edges[e].faces.into_iter().filter(|&f| f < clues.len() && clues[f].is_some()));
            }
        }
    }

    /// The easiest level that finishes it. `None` if none does.
    pub fn level(&self, clues: &[Clue]) -> Option<Level> {
        LEVELS.into_iter().find(|&level| self.solve(clues, &mut vec![OPEN; self.grid.edges.len()], level))
    }

    /// The easiest step from here, with as little as possible to look at.
    pub fn next(&self, clues: &[Clue], state: &[u8]) -> Option<Step> {
        if self.finished(clues, state) {
            return None;
        }
        let numbers = (0..clues.len()).filter_map(|f| self.number(clues, state, f));
        let step = numbers.min_by_key(|s| s.edges.len()).or_else(|| (0..self.grid.dots.len()).find_map(|d| self.dot(state, d)));
        if step.is_some() {
            return step;
        }
        if let Some(step) = self.loops(clues, state).into_iter().next() {
            return Some(step);
        }
        for f in (0..clues.len()).filter(|&f| clues[f].is_some()) {
            let edges = self.news(&self.touching(clues, state, 1, &[f]), state);
            if !edges.is_empty() {
                return Some(Step { edges, reason: Reason::Cell, faces: vec![f], dot: None });
            }
        }
        let all: Vec<usize> = (0..clues.len()).filter(|&f| clues[f].is_some()).collect();
        let pair = |faces: &[usize]| self.touching(clues, state, 2, faces);
        if let Some(step) = self.fewest(state, Reason::Pair, &all, pair) {
            return Some(step);
        }
        let side = self.side_edges(state).into_iter().map(|(e, what)| (self.way_around(state, e), e, what));
        if let Some((faces, e, what)) = side.min_by_key(|(way, ..)| way.len()) {
            return Some(Step { edges: vec![(e, what)], reason: Reason::Side, faces, dot: None });
        }
        self.fewest(state, Reason::Chain, &all, |faces| self.chain(clues, state, faces))
    }

    /// An edge that `known` settles, with only the numbers it takes to.
    fn fewest(&self, state: &[u8], reason: Reason, all: &[usize], known: impl Fn(&[usize]) -> Known) -> Option<Step> {
        let news = self.news(&known(all), state);
        let mut best: Option<(usize, u8, Vec<usize>)> = None;
        // A few are enough to choose from.
        for &(e, what) in news.iter().take(6) {
            let far = self.away(e);
            let settles = |faces: &[usize]| self.news(&known(faces), state).contains(&(e, what));
            // Take in more of the board until it's enough, then leave out all that can be.
            let near = |r: usize| all.iter().copied().filter(|&f| far[f] <= r).collect::<Vec<usize>>();
            let mut faces = (0..).map(near).find(|faces| faces.len() == all.len() || settles(faces))?;
            faces.sort_by_key(|&f| far[f]);
            for i in (0..faces.len()).rev() {
                let mut fewer = faces.clone();
                fewer.remove(i);
                if settles(&fewer) {
                    faces = fewer;
                }
            }
            if best.as_ref().is_none_or(|b| faces.len() < b.2.len()) {
                best = Some((e, what, faces));
            }
        }
        let (e, what, faces) = best?;
        Some(Step { edges: vec![(e, what)], reason, faces, dot: None })
    }

    /// How many faces away each face is from an edge.
    fn away(&self, e: usize) -> Vec<usize> {
        let grid = self.grid;
        let mut far = vec![usize::MAX; grid.faces.len()];
        let mut queue: std::collections::VecDeque<usize> = grid.edges[e].faces.into_iter().filter(|&f| f < far.len()).collect();
        queue.iter().for_each(|&f| far[f] = 0);
        while let Some(f) = queue.pop_front() {
            for &d in &grid.faces[f].dots {
                for &c in &grid.dots[d].corners {
                    let g = grid.corners[c].face;
                    if g < far.len() && far[g] == usize::MAX {
                        far[g] = far[f] + 1;
                        queue.push_back(g);
                    }
                }
            }
        }
        far
    }

    /// The faces on the shortest way from one side of an edge to the other that crosses only
    /// edges already settled.
    fn way_around(&self, state: &[u8], e: usize) -> Vec<usize> {
        let grid = self.grid;
        let [start, end] = grid.edges[e].faces;
        let mut from = vec![usize::MAX; grid.faces.len() + 1];
        from[start] = start;
        let mut beside: Vec<Vec<usize>> = vec![Vec::new(); from.len()];
        for edge in grid.edges.iter().enumerate().filter(|(e, _)| state[*e] != OPEN).map(|(_, edge)| edge) {
            let [f, g] = edge.faces;
            beside[f].push(g);
            beside[g].push(f);
        }
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(f) = queue.pop_front() {
            for &g in &beside[f] {
                if from[g] == usize::MAX {
                    from[g] = f;
                    queue.push_back(g);
                }
            }
        }
        let mut way = vec![end];
        while *way.last().expect("never empty") != start {
            way.push(from[*way.last().expect("never empty")]);
        }
        way
    }
}

/// The same pairs, with the edges the other way around.
fn swap(pairs: u8) -> u8 {
    pairs & ALIKE | (pairs & 0b0010) << 1 | (pairs & 0b0100) >> 1
}
