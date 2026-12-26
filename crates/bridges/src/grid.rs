//! The islands, and the ways between them.

use std::ops::{BitOr, RangeInclusive, Sub};

const SIDES: RangeInclusive<usize> = 3..=16;

/// What a way holds: 0, 1, or 2 bridges, or this, marked as having none.
pub const NONE: u8 = 3;

/// A set of islands. The biggest grid has room for 128.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Set(u128);

impl Set {
    pub fn of(island: usize) -> Self {
        Set(1 << island)
    }
    pub fn contains(self, island: usize) -> bool {
        self.0 >> island & 1 != 0
    }
    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    /// In order.
    pub fn iter(mut self) -> impl Iterator<Item = usize> {
        std::iter::from_fn(move || {
            let first = (self.0 != 0).then(|| self.0.trailing_zeros() as usize)?;
            self.0 &= self.0 - 1;
            Some(first)
        })
    }
}
impl FromIterator<usize> for Set {
    fn from_iter<T: IntoIterator<Item = usize>>(islands: T) -> Self {
        islands.into_iter().fold(Set::default(), |set, i| set | Set::of(i))
    }
}
impl BitOr for Set {
    type Output = Set;
    fn bitor(self, other: Set) -> Set {
        Set(self.0 | other.0)
    }
}
/// What's in the first and not the second.
impl Sub for Set {
    type Output = Set;
    fn sub(self, other: Set) -> Set {
        Set(self.0 & !other.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Island {
    pub x: usize,
    pub y: usize,
    /// How many bridges it needs.
    pub number: u8,
}

/// Two islands in line, with no other between them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// The left or upper one first.
    pub ends: [usize; 2],
    /// The ways it can't be used along with.
    pub crosses: Vec<usize>,
    /// The most bridges it could have, going by the numbers at its ends.
    pub most: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    /// Row by row.
    pub islands: Vec<Island>,
    pub ways: Vec<Way>,
    /// The ways at each island.
    pub at: Vec<Vec<usize>>,
}

impl Grid {
    /// `None` if the size is out of range, or the islands are out of order, off the grid, or
    /// side by side, which would leave no room for a bridge.
    pub fn new(w: usize, h: usize, islands: Vec<Island>) -> Option<Self> {
        let place = |i: &Island| (i.y, i.x);
        let touch = |a: &Island, b: &Island| a.x.abs_diff(b.x) + a.y.abs_diff(b.y) == 1;
        let ok = SIDES.contains(&w)
            && SIDES.contains(&h)
            && (2..=128).contains(&islands.len())
            && islands.is_sorted_by(|a, b| place(a) < place(b))
            && islands.iter().all(|i| i.x < w && i.y < h && (1..=8).contains(&i.number))
            && !islands.iter().enumerate().any(|(i, a)| islands[i + 1..].iter().any(|b| touch(a, b)));
        if !ok {
            return None;
        }
        let mut ways: Vec<Way> = Vec::new();
        for (a, i) in islands.iter().enumerate() {
            // They're in order, so the next one along is also the closest.
            let mut after = islands.iter().enumerate().skip(a + 1);
            let right = after.clone().find(|(_, j)| j.y == i.y);
            let down = after.find(|(_, j)| j.x == i.x);
            for (b, j) in right.into_iter().chain(down) {
                ways.push(Way { ends: [a, b], crosses: Vec::new(), most: i.number.min(j.number).min(2) });
            }
        }
        let span = |way: &Way| way.ends.map(|i| islands[i]);
        let cross = |one: &Way, two: &Way| {
            let ([a, b], [c, d]) = (span(one), span(two));
            let over = |a: Island, b: Island, c: Island, d: Island| {
                a.y == b.y && c.x == d.x && a.x < c.x && c.x < b.x && c.y < a.y && a.y < d.y
            };
            over(a, b, c, d) || over(c, d, a, b)
        };
        let crosses: Vec<Vec<usize>> =
            ways.iter().map(|one| (0..ways.len()).filter(|&k| cross(one, &ways[k])).collect()).collect();
        ways.iter_mut().zip(crosses).for_each(|(way, crosses)| way.crosses = crosses);
        let at = (0..islands.len()).map(|i| (0..ways.len()).filter(|&k| ways[k].ends.contains(&i)).collect()).collect();
        Some(Grid { w, h, islands, ways, at })
    }

    /// Change every number to match these bridges.
    pub fn renumber(&mut self, bridges: &[u8]) {
        for i in 0..self.islands.len() {
            self.islands[i].number = self.count(bridges, i) as u8;
        }
        for way in &mut self.ways {
            way.most = way.ends.iter().fold(2, |most, &i| self.islands[i].number.min(most));
        }
    }

    pub fn number(&self, island: usize) -> usize {
        self.islands[island].number as usize
    }

    /// How many bridges an island has.
    pub fn count(&self, bridges: &[u8], island: usize) -> usize {
        self.at[island].iter().map(|&k| bridges[k] as usize).sum()
    }

    /// The islands in groups, joined by the ways that `open` lets through.
    pub fn groups(&self, open: impl Fn(usize) -> bool) -> Vec<Set> {
        let mut left: Set = (0..self.islands.len()).collect();
        let mut groups = Vec::new();
        while let Some(first) = left.iter().next() {
            let mut group = Set::of(first);
            let mut next = vec![first];
            while let Some(i) = next.pop() {
                for &k in self.at[i].iter().filter(|&&k| open(k)) {
                    for end in self.ways[k].ends {
                        if !group.contains(end) {
                            group = group | Set::of(end);
                            next.push(end);
                        }
                    }
                }
            }
            left = left - group;
            groups.push(group);
        }
        groups
    }

    /// Every number is right, no bridges cross, and they join everything together.
    pub fn finished(&self, bridges: &[u8]) -> bool {
        (0..self.islands.len()).all(|i| self.count(bridges, i) == self.number(i))
            && self.ways.iter().zip(bridges).all(|(way, &n)| n == 0 || way.crosses.iter().all(|&k| bridges[k] == 0))
            && self.groups(|k| bridges[k] > 0).len() == 1
    }
}
