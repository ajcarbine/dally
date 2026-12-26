//! Grows a puzzle outward from one island, a bridge at a time. The solver has to
//! be able to finish it after each one, so there's never anything to repair. Of
//! a few it could add, it takes the one that leaves the most to think about.

use crate::grid::{Grid, Island};
use crate::solver::{Level, Reason, Solver, Work};
use dally_rng::Rng;
use std::ops::RangeInclusive;

/// Smaller ones don't have room for a puzzle that isn't Easy.
const SIDES: RangeInclusive<usize> = 5..=16;
/// How many bridges to weigh up at a time.
const CHOICES: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub grid: Grid,
    pub level: Level,
    /// How many bridges each way has.
    pub solution: Vec<u8>,
}

/// A puzzle that needs exactly this level. `None` if the size is out of range.
pub fn generate(w: usize, h: usize, level: Level, rng: &mut Rng) -> Option<Puzzle> {
    if !SIDES.contains(&w) || !SIDES.contains(&h) {
        return None;
    }
    // Bigger puzzles that aren't Easy should be so more than once.
    let hard = if level == Level::Easy { 0 } else { 1 + w * h / 60 };
    loop {
        let layout = Layout::grow(w, h, level, rng);
        let Some((grid, work)) = layout.solve(level) else { continue };
        if layout.full() && work.level() == level && work.uses.iter().sum::<usize>() >= hard {
            return Some(Puzzle { grid, level, solution: work.bridges });
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Square {
    Sea,
    Bridge,
    Island,
}

/// One or two bridges, between the islands on two squares.
type Join = ([usize; 2], u8);

struct Layout {
    w: usize,
    h: usize,
    squares: Vec<Square>,
    joins: Vec<Join>,
}

impl Layout {
    fn grow(w: usize, h: usize, level: Level, rng: &mut Rng) -> Layout {
        let mut squares = vec![Square::Sea; w * h];
        squares[rng.below(w * h)] = Square::Island;
        let mut layout = Layout { w, h, squares, joins: Vec::new() };
        // Close to a third of the squares is about as many as fit.
        let islands = w * h * (24 + rng.below(7)) / 100;
        let mut misses = 0;
        while misses < 6 {
            let mut best: Option<(usize, Join)> = None;
            for _ in 0..CHOICES {
                let Some(join) = layout.pick(islands, rng) else { continue };
                let was = layout.add(join);
                if let Some((_, work)) = layout.solve(level) {
                    let score = interest(&work);
                    if best.is_none_or(|(most, _)| score > most) {
                        best = Some((score, join));
                    }
                }
                layout.remove(was);
            }
            match best {
                Some((_, join)) => drop(layout.add(join)),
                None => misses += 1,
            }
        }
        layout
    }

    /// Something to add: a new island, if there are to be more, or a bridge between two that
    /// don't have one.
    fn pick(&self, islands: usize, rng: &mut Rng) -> Option<Join> {
        let (w, h) = (self.w, self.h);
        let all: Vec<usize> = (0..w * h).filter(|&c| self.squares[c] == Square::Island).collect();
        (0..40).find_map(|_| {
            let from = all[rng.below(all.len())];
            // How far to the edge, and how far apart the squares are, that way.
            let (x, y) = (from % w, from / w);
            let (room, by) = [(x, -1), (w - 1 - x, 1), (y, -(w as isize)), (h - 1 - y, w as isize)][rng.below(4)];
            let along = |n: usize| from.wrapping_add_signed(by * n as isize);
            let sea = (1..=room).take_while(|&n| self.squares[along(n)] == Square::Sea).count();
            let meets = sea < room && self.squares[along(sea + 1)] == Square::Island;
            let far = if meets && rng.below(3) == 0 {
                sea + 1
            } else if all.len() < islands {
                let spots: Vec<usize> = (2..=sea.min(6)).filter(|&n| self.clear(along(n))).collect();
                if spots.is_empty() {
                    return None;
                }
                // Mostly short, so there's room for more.
                spots[rng.below(spots.len()).min(rng.below(spots.len()))]
            } else {
                return None;
            };
            Some(([from.min(along(far)), from.max(along(far))], 1 + (rng.below(5) < 2) as u8))
        })
    }

    /// Whether no island is right beside this square.
    fn clear(&self, c: usize) -> bool {
        let (x, y) = (c % self.w, c / self.w);
        let island = |c: usize| self.squares[c] == Square::Island;
        !(x > 0 && island(c - 1) || x + 1 < self.w && island(c + 1) || y > 0 && island(c - self.w) || y + 1 < self.h && island(c + self.w))
    }

    /// Returns the squares as they were.
    fn add(&mut self, (ends, n): Join) -> Vec<Square> {
        let was = self.squares.clone();
        let by = if ends[1] - ends[0] < self.w { 1 } else { self.w };
        (ends[0]..ends[1]).step_by(by).for_each(|c| self.squares[c] = Square::Bridge);
        ends.into_iter().for_each(|c| self.squares[c] = Square::Island);
        self.joins.push((ends, n));
        was
    }

    /// Take away the last one.
    fn remove(&mut self, was: Vec<Square>) {
        self.squares = was;
        self.joins.pop();
    }

    /// The puzzle this makes, if this level is enough to finish it.
    fn solve(&self, level: Level) -> Option<(Grid, Work)> {
        let islands = (0..self.squares.len()).filter(|&c| self.squares[c] == Square::Island);
        let mut grid = Grid::new(self.w, self.h, islands.map(|c| Island { x: c % self.w, y: c / self.w, number: 1 }).collect())?;
        let ends = |k: usize| grid.ways[k].ends.map(|i| grid.islands[i].y * self.w + grid.islands[i].x);
        let bridges: Vec<u8> = (0..grid.ways.len()).map(|k| self.joins.iter().find(|j| j.0 == ends(k)).map_or(0, |j| j.1)).collect();
        grid.renumber(&bridges);
        let work = Solver::new(&grid).work(level);
        work.finished.then_some((grid, work))
    }

    /// Whether there are enough islands, out to every edge.
    fn full(&self) -> bool {
        let (w, h) = (self.w, self.h);
        let islands: Vec<usize> = (0..w * h).filter(|&c| self.squares[c] == Square::Island).collect();
        let edges: [fn(usize, usize, usize) -> bool; 4] = [|c, w, _| c % w == 0, |c, w, _| c % w == w - 1, |c, w, _| c < w, |c, w, h| c >= w * (h - 1)];
        islands.len() * 100 >= w * h * 22 && edges.iter().all(|on| islands.iter().any(|&c| on(c, w, h)))
    }
}

/// How much there is to a puzzle: steps that take more than one island at a time, and then ways
/// that turn out to have no bridge.
fn interest(work: &Work) -> usize {
    let steps = work.uses.iter().sum::<usize>() + 2 * work.uses[Reason::Chain as usize];
    steps * 4 + work.bridges.iter().filter(|&&n| n == 0).count()
}
