//! Squares, the edges between them, and the dots.

/// A square that no dot has.
pub const NONE: u8 = u8::MAX;

/// Dots are kept as bits, so this is as many as there can be.
pub const MOST_DOTS: usize = 64;

/// A set of squares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Set([u64; 4]);

impl Set {
    pub fn insert(&mut self, c: usize) -> bool {
        let new = !self.contains(c);
        self.0[c / 64] |= 1 << (c % 64);
        new
    }
    pub fn remove(&mut self, c: usize) {
        self.0[c / 64] &= !(1 << (c % 64));
    }
    pub fn contains(&self, c: usize) -> bool {
        self.0[c / 64] >> (c % 64) & 1 == 1
    }
    pub fn iter(self) -> impl Iterator<Item = usize> {
        (0..4).flat_map(move |k| bits(self.0[k]).map(move |c| k * 64 + c))
    }
    pub(crate) fn join(self, other: Set, with: impl Fn(u64, u64) -> u64) -> Set {
        Set(std::array::from_fn(|k| with(self.0[k], other.0[k])))
    }
    /// Every square moved this many places on, from 1 to 63.
    fn on(self, n: usize) -> Set {
        Set(std::array::from_fn(|k| self.0[k] << n | if k > 0 { self.0[k - 1] >> (64 - n) } else { 0 }))
    }
    fn back(self, n: usize) -> Set {
        Set(std::array::from_fn(|k| self.0[k] >> n | if k < 3 { self.0[k + 1] << (64 - n) } else { 0 }))
    }
}

pub(crate) fn bits(mut set: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let i = (set != 0).then(|| set.trailing_zeros() as usize)?;
        set &= set - 1;
        Some(i)
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    /// Where each dot is, in half squares from the top left. An odd number is the middle of a
    /// square, and an even one is the line between two.
    pub dots: Vec<(usize, usize)>,
    /// The squares each dot touches: one, two, or four. They can only be its own.
    pub home: Vec<Vec<usize>>,
    /// The two squares on either side of each edge inside the board.
    pub edges: Vec<[usize; 2]>,
    /// Each square's edges, with the square across each.
    pub around: Vec<Vec<(usize, usize)>>,
    /// The opposite of each square, for each dot in turn. `NONE` if it's off the board.
    opposite: Vec<u8>,
    /// Every square but those on the left side, and every one but those on the right.
    inner: [Set; 2],
}

impl Grid {
    /// `None` if the size is out of range, or the dots are off the board or too close together.
    pub fn new(w: usize, h: usize, dots: Vec<(usize, usize)>) -> Option<Self> {
        let sides = 5..=14;
        if !sides.contains(&w) || !sides.contains(&h) || dots.is_empty() || dots.len() > MOST_DOTS {
            return None;
        }
        if dots.iter().any(|&(x, y)| x == 0 || y == 0 || x >= 2 * w || y >= 2 * h) {
            return None;
        }
        let home: Vec<Vec<usize>> = dots.iter().map(|&dot| touching(w, dot)).collect();
        let mut taken = Set::default();
        if !home.iter().flatten().all(|&c| taken.insert(c)) {
            return None;
        }
        let across = (0..w * h).filter(|c| c % w + 1 < w).map(|c| [c, c + 1]);
        let down = (0..w * h).filter(|c| c / w + 1 < h).map(|c| [c, c + w]);
        let edges: Vec<[usize; 2]> = across.chain(down).collect();
        let mut around = vec![Vec::new(); w * h];
        for (e, &[a, b]) in edges.iter().enumerate() {
            around[a].push((e, b));
            around[b].push((e, a));
        }
        let mut opposite = vec![NONE; dots.len() * w * h];
        for (&(dx, dy), row) in dots.iter().zip(opposite.chunks_mut(w * h)) {
            // Only squares whose opposites are on the board.
            for y in dy.saturating_sub(h)..dy.min(h) {
                for x in dx.saturating_sub(w)..dx.min(w) {
                    row[y * w + x] = ((dy - 1 - y) * w + dx - 1 - x) as u8;
                }
            }
        }
        let mut inner = [Set::default(); 2];
        for c in 0..w * h {
            _ = c % w > 0 && inner[0].insert(c);
            _ = c % w + 1 < w && inner[1].insert(c);
        }
        Some(Grid { w, h, dots, home, edges, around, opposite, inner })
    }

    pub fn squares(&self) -> usize {
        self.w * self.h
    }

    /// Where a square lands when it's turned halfway around a dot, if that's on the board.
    pub fn opposite(&self, c: usize, dot: usize) -> Option<usize> {
        let o = self.opposite[dot * self.squares() + c];
        (o != NONE).then_some(o as usize)
    }

    /// Only the squares that the dots touch have one.
    pub fn start(&self) -> Vec<u8> {
        let mut owner = vec![NONE; self.squares()];
        for (i, home) in self.home.iter().enumerate() {
            home.iter().for_each(|&c| owner[c] = i as u8);
        }
        owner
    }

    /// Whether a dot could have this square, going only by its opposite: that has to be on the
    /// board, and neither can belong to another dot.
    pub fn fits(&self, owner: &[u8], c: usize, dot: usize) -> bool {
        let free = |c: usize| owner[c] == NONE || owner[c] as usize == dot;
        free(c) && self.opposite(c, dot).is_some_and(free)
    }

    /// Every square that can be reached from the first ones through those that are `open`, all
    /// directions at once.
    pub(crate) fn spread(&self, from: Set, open: Set) -> Set {
        let and = |a, b| a & b;
        let or = |a, b| a | b;
        let mut now = from;
        loop {
            let across = now.on(1).join(self.inner[0], and).join(now.back(1).join(self.inner[1], and), or);
            let next = now.on(self.w).join(now.back(self.w), or).join(across, or).join(open, and).join(now, or);
            if next == now {
                return now;
            }
            now = next;
        }
    }

    /// The same, one square at a time, and without going over an edge that's `shut`.
    pub fn flood(&self, from: &[usize], open: impl Fn(usize) -> bool, shut: impl Fn(usize) -> bool) -> Set {
        let mut seen = Set::default();
        let mut queue: Vec<usize> = from.iter().copied().filter(|&c| seen.insert(c)).collect();
        while let Some(c) = queue.pop() {
            for &(e, next) in &self.around[c] {
                if !seen.contains(next) && !shut(e) && open(next) {
                    seen.insert(next);
                    queue.push(next);
                }
            }
        }
        seen
    }
}

/// The squares that a dot touches.
pub(crate) fn touching(w: usize, (x, y): (usize, usize)) -> Vec<usize> {
    let span = |v: usize| (v - 1) / 2..=v / 2;
    span(y).flat_map(|y| span(x).map(move |x| y * w + x)).collect()
}
