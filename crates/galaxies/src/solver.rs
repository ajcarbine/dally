//! Solves the way a person would, easiest reasons first, and never guesses.
//!
//! All it keeps is which dot has each square. What each dot could still have
//! follows from that, so a hint only depends on what's on the board.

use crate::grid::{bits, Grid, Set, NONE};

/// Easiest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Reason {
    /// For every other dot, the opposite square is off the board or taken.
    Opposite = 0,
    /// No other dot has a way into the square: none could have a square beside it.
    Beside = 1,
    /// No other dot has a way to get to the square, going any distance.
    Reach = 2,
    /// The dot has a square that it can only get to through here.
    Path = 3,
    /// With any other dot, some square would be left without one, or cut off from its own.
    Chain = 4,
}

pub const REASONS: [Reason; 5] = [Reason::Opposite, Reason::Beside, Reason::Reach, Reason::Path, Reason::Chain];

impl Reason {
    pub fn level(self) -> Level {
        match self {
            Reason::Opposite | Reason::Beside => Level::Easy,
            Reason::Reach => Level::Medium,
            Reason::Path | Reason::Chain => Level::Hard,
        }
    }
}

/// How many more squares, with their opposites, a `Chain` in a puzzle can follow before
/// something goes wrong. Any longer, and it's trial and error.
const LONGEST: usize = 4;
/// The most dots a square can have left for a `Chain` to settle it.
const MOST_TRIED: u32 = 3;

/// The hardest reason a puzzle needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// Looking at a square, its opposites, and what's beside it.
    Easy = 0,
    /// Also what each galaxy can get to.
    Medium = 1,
    /// Also joining up a galaxy that's in two pieces, and what a square means for others.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
}

/// Something that follows from the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub reason: Reason,
    pub square: usize,
    pub dot: usize,
    /// What shows it. For `Path`, the square that would be cut off. For `Chain`, the ones that
    /// would be left out, one for each other dot.
    pub because: Vec<usize>,
}

pub struct Solver<'a> {
    grid: &'a Grid,
}

/// Which dot has each square, and where each one can still get to.
#[derive(Clone)]
struct View<'a> {
    grid: &'a Grid,
    owner: Vec<u8>,
    /// The dots that fit each square, going only by its opposites, as bits.
    fits: Vec<u64>,
    /// The same, as the squares for each dot.
    room: Vec<Set>,
    /// Edges known to be between two galaxies.
    shut: &'a [bool],
    reach: Vec<Set>,
    /// The dots that can reach each square, as bits.
    could: Vec<u64>,
}

impl<'a> View<'a> {
    /// `far` is whether to keep up with where dots can get to. It takes the longest, and Easy
    /// doesn't need it.
    fn new(grid: &'a Grid, owner: &[u8], shut: &'a [bool], far: bool) -> Self {
        let none = vec![Set::default(); grid.dots.len()];
        let fit = |c: usize| (0..grid.dots.len()).fold(0, |set, i| set | (grid.fits(owner, c, i) as u64) << i);
        let fits: Vec<u64> = (0..grid.squares()).map(fit).collect();
        let mut room = none.clone();
        fits.iter().enumerate().for_each(|(c, &set)| bits(set).for_each(|i| _ = room[i].insert(c)));
        let mut view = View { grid, owner: owner.to_vec(), fits, room, shut, reach: none, could: vec![0; grid.squares()] };
        (0..grid.dots.len()).filter(|_| far).for_each(|i| view.look(i));
        view
    }

    /// Work out again where a dot can get to.
    fn look(&mut self, i: usize) {
        let now = self.spread(i, self.room[i]);
        now.join(self.reach[i], |a, b| a ^ b).iter().for_each(|c| self.could[c] ^= 1 << i);
        self.reach[i] = now;
    }

    /// Where a dot can get to through these squares.
    fn spread(&self, i: usize, room: Set) -> Set {
        let home = &self.grid.home[i];
        if self.shut.contains(&true) {
            return self.grid.flood(home, |c| room.contains(c), |e| self.shut[e]);
        }
        let mut from = Set::default();
        home.iter().for_each(|&c| _ = from.insert(c));
        self.grid.spread(from, room)
    }

    /// Where a dot could get to if it couldn't have this square, or its opposite.
    fn reach_without(&self, i: usize, c: usize) -> Set {
        let mut room = self.room[i];
        room.remove(c);
        self.grid.opposite(c, i).into_iter().for_each(|o| room.remove(o));
        self.spread(i, room)
    }

    fn claim(&mut self, c: usize, i: usize) {
        let o = self.grid.opposite(c, i).expect("it was found by its opposite");
        for c in [c, o] {
            self.owner[c] = i as u8;
            bits(self.fits[c] & !(1 << i)).for_each(|other| self.room[other].remove(c));
            self.fits[c] &= 1 << i;
            for other in (0..self.grid.dots.len()).filter(|&other| other != i) {
                if let Some(o) = self.grid.opposite(c, other) {
                    self.fits[o] &= !(1 << other);
                    self.room[other].remove(o);
                }
            }
        }
        let mut lost = (self.could[c] | self.could[o]) & !(1 << i);
        while lost != 0 {
            self.look(lost.trailing_zeros() as usize);
            lost &= lost - 1;
        }
    }

    /// A square that no dot can have, or that its own can't get to.
    fn stranded(&self) -> Option<usize> {
        (0..self.owner.len()).find(|&c| match self.owner[c] {
            NONE => self.could[c] == 0,
            i => self.could[c] >> i & 1 == 0,
        })
    }

    fn open(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.owner.len()).filter(|&c| self.owner[c] == NONE)
    }

    /// The squares that have only one dot in one of the lists above, and that dot.
    fn single<'b>(&'b self, dots: &'b [u64]) -> impl Iterator<Item = (usize, usize)> + 'b {
        self.open().filter(|&c| dots[c].count_ones() == 1).map(|c| (c, dots[c].trailing_zeros() as usize))
    }

    /// If this dot can't have this square, how many others it takes to show that, up to
    /// `LONGEST`, and the one that's left out.
    fn refuted(&self, c: usize, i: usize) -> Option<(usize, usize)> {
        let mut view = self.clone();
        view.claim(c, i);
        for length in 0..=LONGEST {
            if let Some(out) = view.stranded() {
                return Some((length, out));
            }
            let (next, i) = view.single(&view.could).next()?;
            view.claim(next, i);
        }
        None
    }
}

impl<'a> Solver<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        Solver { grid }
    }

    /// The easiest thing that follows from who has what, and from the edges known to be `shut`.
    /// All of it has to be right.
    pub fn next(&self, owner: &[u8], shut: &[bool]) -> Option<Step> {
        self.step(&View::new(self.grid, owner, shut, true), Level::Hard)
    }

    fn step(&self, view: &View, most: Level) -> Option<Step> {
        let grid = self.grid;
        // One beside what the dot already has is the easiest to see.
        let beside = |c: usize, i: usize| grid.around[c].iter().any(|&(_, n)| view.owner[n] as usize == i);
        let best = |found: Vec<(usize, usize)>| found.iter().copied().find(|&(c, i)| beside(c, i)).or(found.first().copied());
        let step = |reason, (square, dot), because| Some(Step { reason, square, dot, because });

        if let Some(found) = best(view.single(&view.fits).collect()) {
            return step(Reason::Opposite, found, Vec::new());
        }
        let ways = |c: usize| grid.around[c].iter().filter(|&&(e, _)| !view.shut.get(e).copied().unwrap_or(false));
        let into = |c: usize| view.fits[c] & ways(c).fold(0, |set, &(_, n)| set | view.fits[n]);
        let near: Vec<u64> = (0..grid.squares()).map(into).collect();
        if let Some(found) = best(view.single(&near).collect()) {
            return step(Reason::Beside, found, Vec::new());
        }
        if most == Level::Easy {
            return None;
        }
        if let Some(found) = best(view.single(&view.could).collect()) {
            return step(Reason::Reach, found, Vec::new());
        }
        if most == Level::Medium {
            return None;
        }

        for i in 0..grid.dots.len() {
            let has = |c: usize| view.owner[c] as usize == i;
            let joined = grid.flood(&grid.home[i], has, |_| false);
            let Some(apart) = (0..grid.squares()).find(|&c| has(c) && !joined.contains(c)) else { continue };
            let through = |c: &usize| view.reach[i].contains(*c) && !view.reach_without(i, *c).contains(apart);
            if let Some(found) = best(view.open().filter(through).map(|c| (c, i)).collect()) {
                return step(Reason::Path, found, vec![apart]);
            }
        }

        // The shortest, with the fewest dots to try.
        let mut shortest: Option<((usize, usize), Step)> = None;
        for c in view.open().filter(|&c| (2..=MOST_TRIED).contains(&view.could[c].count_ones())) {
            let (mut left, mut length, mut because) = (Vec::new(), 0, Vec::new());
            for dot in bits(view.could[c]) {
                match view.refuted(c, dot) {
                    Some((n, out)) => {
                        length = length.max(n);
                        because.push(out);
                    }
                    None => left.push(dot),
                }
                if left.len() > 1 {
                    break;
                }
            }
            let &[dot] = left.as_slice() else { continue };
            let size = (length, because.len());
            if shortest.as_ref().is_none_or(|(least, _)| size < *least) {
                because.sort_unstable();
                because.dedup();
                shortest = Some((size, Step { reason: Reason::Chain, square: c, dot, because }));
            }
            if size == (0, 1) {
                break;
            }
        }
        shortest.map(|(_, step)| step)
    }

    /// Who has what in the end, and the level that takes. `None` if it needs anything harder than
    /// `most`, which includes having more than one solution, or none.
    pub fn solve(&self, most: Level) -> Option<(Level, Vec<u8>)> {
        let Work { owner, uses } = self.work(most);
        // Dots that weren't made by the generator can leave a galaxy in pieces.
        if View::new(self.grid, &owner, &[], true).stranded().is_some() {
            return None;
        }
        let level = LEVELS.into_iter().rev().find(|&level| uses[level as usize] > 0).unwrap_or(Level::Easy);
        (!owner.contains(&NONE)).then_some((level, owner))
    }

    /// Go as far as this level can.
    pub(crate) fn work(&self, most: Level) -> Work {
        let mut view = View::new(self.grid, &self.grid.start(), &[], most > Level::Easy);
        let mut uses = [0; LEVELS.len()];
        loop {
            let Some(step) = self.step(&view, most) else { return Work { owner: view.owner, uses } };
            uses[step.reason.level() as usize] += 1;
            view.claim(step.square, step.dot);
        }
    }
}

/// How far a puzzle got.
pub(crate) struct Work {
    /// `NONE` for each square that's still open.
    pub owner: Vec<u8>,
    /// How many steps there were of each level.
    pub uses: [usize; LEVELS.len()],
}
