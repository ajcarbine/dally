//! The walls, and which squares a bulb would light.

use std::ops::{BitAnd, BitOr, RangeInclusive, Sub};

const SIDES: RangeInclusive<usize> = 3..=16;

/// A set of squares. The biggest board has 256.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Set([u64; 4]);

impl Set {
    pub fn insert(&mut self, c: usize) {
        self.0[c / 64] |= 1 << (c % 64);
    }
    pub fn contains(&self, c: usize) -> bool {
        self.0[c / 64] >> (c % 64) & 1 != 0
    }
    pub fn len(&self) -> usize {
        self.0.iter().map(|n| n.count_ones() as usize).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.0 == [0; 4]
    }
    /// In order.
    pub fn iter(self) -> impl Iterator<Item = usize> {
        self.0.into_iter().enumerate().flat_map(|(i, mut n)| {
            std::iter::from_fn(move || {
                let bit = (n != 0).then(|| n.trailing_zeros() as usize)?;
                n &= n - 1;
                Some(i * 64 + bit)
            })
        })
    }
    fn zip(self, other: Set, f: impl Fn(u64, u64) -> u64) -> Set {
        Set(std::array::from_fn(|i| f(self.0[i], other.0[i])))
    }
}

impl FromIterator<usize> for Set {
    fn from_iter<T: IntoIterator<Item = usize>>(squares: T) -> Self {
        let mut set = Set::default();
        squares.into_iter().for_each(|c| set.insert(c));
        set
    }
}
impl BitAnd for Set {
    type Output = Set;
    fn bitand(self, other: Set) -> Set {
        self.zip(other, |a, b| a & b)
    }
}
impl BitOr for Set {
    type Output = Set;
    fn bitor(self, other: Set) -> Set {
        self.zip(other, |a, b| a | b)
    }
}
/// What's in the first and not the second.
impl Sub for Set {
    type Output = Set;
    fn sub(self, other: Set) -> Set {
        self.zip(other, |a, b| a & !b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Square {
    Open,
    /// With how many bulbs touch its sides, if it says.
    Wall(Option<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub squares: Vec<Square>,
    /// Everything that isn't a wall.
    pub open: Set,
    /// What a bulb in each square would light, itself included. Empty for walls.
    pub reach: Vec<Set>,
    /// The open squares that touch each square's sides.
    pub sides: Vec<Set>,
}

impl Grid {
    /// `None` if the size is out of range, or doesn't match the squares.
    pub fn new(w: usize, h: usize, squares: Vec<Square>) -> Option<Self> {
        if !SIDES.contains(&w) || !SIDES.contains(&h) || squares.len() != w * h {
            return None;
        }
        // The open squares from `c` on in one direction, up to a wall or the edge.
        let ray = |c: usize, (dx, dy): (isize, isize)| {
            let from = ((c % w) as isize, (c / w) as isize);
            (1..)
                .map(move |k| (from.0 + dx * k, from.1 + dy * k))
                .take_while(|&(x, y)| (0..w as isize).contains(&x) && (0..h as isize).contains(&y))
                .map(|(x, y)| y as usize * w + x as usize)
                .take_while(|&d| squares[d] == Square::Open)
        };
        const WAYS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let all = 0..w * h;
        let open: Set = all.clone().filter(|&c| squares[c] == Square::Open).collect();
        let sides = all.clone().map(|c| WAYS.iter().filter_map(|&way| ray(c, way).next()).collect()).collect();
        let lit = |c: usize| WAYS.iter().flat_map(|&way| ray(c, way)).chain([c]).collect();
        let reach = all.map(|c| if open.contains(c) { lit(c) } else { Set::default() }).collect();
        Some(Grid { w, h, squares, open, reach, sides })
    }

    /// The numbered walls, with their numbers.
    pub fn numbers(&self) -> impl Iterator<Item = (usize, usize)> {
        self.squares.iter().enumerate().filter_map(|(c, s)| match s {
            Square::Wall(Some(n)) => Some((c, *n as usize)),
            _ => None,
        })
    }

    /// Everything these bulbs light, themselves included.
    pub fn lit(&self, bulbs: Set) -> Set {
        bulbs.iter().fold(Set::default(), |lit, b| lit | self.reach[b])
    }

    /// Every open square is lit, every number is right, and no bulb shines on another.
    pub fn finished(&self, bulbs: Set) -> bool {
        self.lit(bulbs) == self.open
            && self.numbers().all(|(wall, n)| (self.sides[wall] & bulbs).len() == n)
            && bulbs.iter().all(|b| (self.reach[b] & bulbs).len() == 1)
    }
}
