//! Which tiles are in the way of which.

use crate::shape::Spot;

/// The most tiles a stack can have.
pub const MAX: usize = 192;

/// A set of tiles, by index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tiles([u64; MAX / 64]);

impl Tiles {
    pub fn all(n: usize) -> Self {
        (0..n).collect()
    }
    pub fn has(&self, i: usize) -> bool {
        self.0[i / 64] >> (i % 64) & 1 == 1
    }
    pub fn add(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }
    pub fn remove(&mut self, i: usize) {
        self.0[i / 64] &= !(1 << (i % 64));
    }
    pub fn is_empty(&self) -> bool {
        self.0 == [0; MAX / 64]
    }
    pub fn meets(&self, other: &Tiles) -> bool {
        self.0.iter().zip(&other.0).any(|(a, b)| a & b != 0)
    }
    pub fn iter(self) -> impl Iterator<Item = usize> {
        self.0.into_iter().enumerate().flat_map(|(k, mut word)| {
            std::iter::from_fn(move || {
                let i = word.trailing_zeros() as usize;
                word &= word.checked_sub(1)?;
                Some(k * 64 + i)
            })
        })
    }
}

impl FromIterator<usize> for Tiles {
    fn from_iter<T: IntoIterator<Item = usize>>(items: T) -> Self {
        let mut out = Tiles::default();
        items.into_iter().for_each(|i| out.add(i));
        out
    }
}

/// Two tiles to take away together, the lower index first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair(pub u8, pub u8);

impl Pair {
    pub fn new(a: usize, b: usize) -> Self {
        Pair(a.min(b) as u8, a.max(b) as u8)
    }
    pub fn tiles(self) -> [usize; 2] {
        [self.0 as usize, self.1 as usize]
    }
}

/// What each tile has on it and at its sides, in a full stack.
#[derive(Clone, Debug)]
pub struct Stack {
    spots: Vec<Spot>,
    above: Vec<Tiles>,
    left: Vec<Tiles>,
    right: Vec<Tiles>,
}

impl Stack {
    /// `spots` can have up to `MAX` tiles.
    pub fn new(spots: &[Spot]) -> Self {
        let near = |test: &dyn Fn(Spot, Spot) -> bool| -> Vec<Tiles> {
            spots.iter().map(|&s| (0..spots.len()).filter(|&i| test(s, spots[i])).collect()).collect()
        };
        let beside = |s: Spot, t: Spot| s.z == t.z && s.y.abs_diff(t.y) < 2;
        Stack {
            above: near(&|s, t| t.z == s.z + 1 && s.overlaps(t)),
            left: near(&|s, t| beside(s, t) && t.x + 2 == s.x),
            right: near(&|s, t| beside(s, t) && s.x + 2 == t.x),
            spots: spots.to_vec(),
        }
    }

    pub fn spots(&self) -> &[Spot] {
        &self.spots
    }

    /// Whether nothing left is on top of `i`, and its left or right side is open.
    pub fn free(&self, i: usize, left: &Tiles) -> bool {
        !self.above[i].meets(left) && !(self.left[i].meets(left) && self.right[i].meets(left))
    }

    /// The free tiles among those left.
    pub fn free_tiles(&self, left: &Tiles) -> Tiles {
        left.iter().filter(|&i| self.free(i, left)).collect()
    }
}
