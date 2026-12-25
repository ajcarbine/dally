//! Solves the way a person would, one named technique at a time, easiest first,
//! and never guesses. Nothing assumes the solution is unique, so a puzzle this
//! solver finishes has exactly one.

use crate::rules::{above, beside, bit, numbers, Mode, Rules};

/// Easiest first, which is also how puzzles are graded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Technique {
    /// A number has one place left in a line.
    HiddenSingle = 0,
    /// A square has one number left.
    NakedSingle = 1,
    /// A run of one or more signs, each square higher than the last, limits how
    /// high the numbers at one end can go, or how low at the other.
    Run = 2,
    /// What's left on one side of a bar limits the other.
    Bar = 3,
    /// A square is higher than both its neighbors in a line, or lower. Those
    /// two can't be the same, so one of them isn't the lowest it could be.
    Between = 4,
    /// Bars that join three or more squares in a line. No number repeats, so
    /// they go straight up or straight down.
    Straight = 5,
    /// With no bar, what's left on one side is all too close to a number for it
    /// to go on the other.
    Apart = 6,
    NakedPair = 7,
    HiddenPair = 8,
    NakedTriple = 9,
    HiddenTriple = 10,
    XWing = 11,
    XyWing = 12,
    Swordfish = 13,
}

pub const TECHNIQUES: [Technique; 14] = {
    use Technique::*;
    [
        HiddenSingle, NakedSingle, Run, Bar, Between, Straight, Apart, NakedPair, HiddenPair, NakedTriple, HiddenTriple,
        XWing, XyWing, Swordfish,
    ]
};

/// The hardest technique a puzzle needs. The two modes divide them up differently,
/// since a puzzle in Adjacent almost never needs a wing or a fish.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// Runs of signs, or bars one at a time, and numbers or squares with one choice left.
    Easy = 0,
    /// In Unequal, also squares between two lower or two higher, pairs, and
    /// triples. In Adjacent, also bars in a line.
    Medium = 1,
    /// In Unequal, also an X-wing, XY-wing, or swordfish. In Adjacent, also gaps
    /// with no bar, and everything Unequal uses for lines.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
    pub fn hardest(self, mode: Mode) -> Technique {
        match (self, mode) {
            (Level::Easy, _) => Technique::Bar,
            (Level::Medium, Mode::Unequal) => Technique::HiddenTriple,
            (Level::Medium, Mode::Adjacent) => Technique::Straight,
            (Level::Hard, _) => Technique::Swordfish,
        }
    }
    /// The level below, which must not be enough.
    pub fn easier(self) -> Option<Level> {
        (self as u8).checked_sub(1).and_then(Level::from_u8)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub technique: Technique,
    /// Lines the reasoning happens in, if it has any in particular.
    pub lines: Vec<usize>,
    /// Squares that make up the pattern. For a placement, the square to fill.
    /// For a run, in order along the signs, ending with the one that limits the
    /// rest. For `Between`, the one between comes first. For `Bar` and `Apart`,
    /// the one that limits the other comes last. For `Straight`, in line order.
    pub cells: Vec<usize>,
    /// Numbers the pattern is about. For a run, the most or least that its last
    /// square can be. For `Between`, the most or least the first can be.
    /// For `Bar`, `Straight`, and `Apart`, every number ruled out.
    pub numbers: u16,
    /// Number that goes in `cells[0]`, or 0 if the step only rules numbers out.
    pub place: u8,
    /// Numbers ruled out, by square.
    pub eliminate: Vec<(usize, u16)>,
    /// Numbers that had to be ruled out already for this to follow, by square.
    pub because: Vec<(usize, u16)>,
}

#[derive(Clone, Debug)]
pub struct Solver<'a> {
    rules: &'a Rules,
    lines: Vec<Vec<usize>>,
    /// Three or more squares joined by bars in a line, as long as they go, and the line.
    straights: Vec<(usize, Vec<usize>)>,
    pub values: Vec<u8>,
    pub marks: Vec<u16>,
}

impl<'a> Solver<'a> {
    pub fn new(rules: &'a Rules, values: &[u8]) -> Self {
        let lines: Vec<Vec<usize>> = (0..rules.size * 2).map(|l| rules.line(l)).collect();
        let joined = |a: &usize, b: &usize| rules.gaps.iter().any(|g| g.bar && g.cells == [*a, *b]);
        let runs = lines.iter().enumerate().flat_map(|(l, line)| line.chunk_by(joined).map(move |run| (l, run.to_vec())));
        Solver {
            rules,
            straights: runs.filter(|(_, run)| run.len() > 2).collect(),
            lines,
            values: values.to_vec(),
            marks: rules.candidates(values),
        }
    }

    pub fn solved(&self) -> bool {
        self.values.iter().all(|&v| v != 0)
    }

    /// Solve as far as techniques up to `hardest` allow. Returns whether that
    /// was enough to finish.
    pub fn run(&mut self, hardest: Technique) -> bool {
        while let Some(step) = self.next_step(hardest) {
            self.apply(&step);
        }
        self.solved()
    }

    pub fn apply(&mut self, step: &Step) {
        if step.place != 0 {
            let cell = step.cells[0];
            self.values[cell] = step.place;
            self.marks[cell] = 0;
            for (c, set) in self.rules.ruled_out(cell, step.place) {
                self.marks[c] &= !set;
            }
        }
        for &(cell, set) in &step.eliminate {
            self.marks[cell] &= !set;
        }
    }

    /// The easiest step available.
    pub fn next_step(&self, hardest: Technique) -> Option<Step> {
        TECHNIQUES.into_iter().take_while(|&t| t <= hardest).find_map(|t| self.find(t))
    }

    /// A step using one particular technique.
    pub fn find(&self, technique: Technique) -> Option<Step> {
        use Technique::*;
        match technique {
            HiddenSingle => self.hidden_single(),
            NakedSingle => self.naked_single(),
            Run => self.signs(),
            Bar | Apart => self.gap(technique),
            Between => self.between(),
            Straight => self.straight(),
            NakedPair => self.naked_subset(2, technique),
            HiddenPair => self.hidden_subset(2, technique),
            NakedTriple => self.naked_subset(3, technique),
            HiddenTriple => self.hidden_subset(3, technique),
            XWing => self.fish(2, technique),
            XyWing => self.wing(),
            Swordfish => self.fish(3, technique),
        }
    }

    /// The way to the next number that goes in: what has to be ruled out first,
    /// and nothing that doesn't.
    pub fn path(&self, hardest: Technique) -> Option<Vec<Step>> {
        let mut solver = self.clone();
        let mut steps = Vec::new();
        loop {
            let step = solver.next_step(hardest)?;
            let before = solver.clone();
            solver.apply(&step);
            let done = step.place != 0;
            steps.push((before, step));
            if done {
                break;
            }
        }
        // Back from the number, keep each step that rules out something a later one relies on.
        let mut wanted = vec![0; self.marks.len()];
        let mut path = Vec::new();
        for (before, mut step) in steps.into_iter().rev() {
            if step.place == 0 {
                let useful = |&(c, set): &(usize, u16)| wanted[c] & set != 0;
                let Some(first) = step.eliminate.iter().position(useful) else { continue };
                if step.technique == Technique::Run {
                    // A shorter run will do.
                    let start = step.eliminate[first].0;
                    let cut = step.cells.iter().position(|&c| c == start).expect("a run rules out along itself");
                    step.eliminate.retain(|(c, _)| step.cells[cut..].contains(c));
                    step.cells.drain(..cut);
                } else if let Technique::Bar | Technique::Straight | Technique::Apart = step.technique {
                    // Each number is ruled out for its own reasons, so leave the others be.
                    step.eliminate.iter_mut().for_each(|(c, set)| *set &= wanted[*c]);
                    step = before.by_number(step);
                }
            }
            for &(c, set) in &step.because {
                wanted[c] |= set;
            }
            path.push(step);
        }
        path.reverse();
        Some(path)
    }

    /// Everywhere in these lines but these squares, `set` is ruled out.
    fn only_in(&self, lines: &[usize], cells: &[usize], set: u16) -> Vec<(usize, u16)> {
        lines.iter().flat_map(|&l| &self.lines[l]).filter(|c| !cells.contains(c)).map(|&c| (c, set)).collect()
    }
    /// These squares hold nothing outside `set`.
    fn only(&self, cells: &[usize], set: u16) -> Vec<(usize, u16)> {
        cells.iter().map(|&c| (c, self.rules.all() & !set)).collect()
    }

    /// Positions within a line where a number can still go.
    fn places(&self, line: usize, number: u8) -> u16 {
        let cells = self.lines[line].iter().enumerate();
        cells.filter(|&(_, &c)| self.marks[c] & bit(number) != 0).fold(0, |set, (i, _)| set | 1 << i)
    }

    /// Give a step what it rules out, or drop it if that's nothing new.
    fn ruling_out(&self, step: Step, targets: impl Iterator<Item = (usize, u16)>) -> Option<Step> {
        let eliminate: Vec<_> = targets.map(|(c, set)| (c, self.marks[c] & set)).filter(|&(_, set)| set != 0).collect();
        (!eliminate.is_empty()).then_some(Step { eliminate, ..step })
    }

    fn hidden_single(&self) -> Option<Step> {
        (0..self.lines.len()).find_map(|l| {
            let (once, twice) = self.lines[l].iter().fold((0, 0), |(once, twice), &c| {
                (once | self.marks[c], twice | once & self.marks[c])
            });
            let place = numbers(once & !twice).next()?;
            let cell = *self.lines[l].iter().find(|&&c| self.marks[c] & bit(place) != 0)?;
            Some(Step {
                technique: Technique::HiddenSingle,
                lines: vec![l],
                cells: vec![cell],
                numbers: bit(place),
                place,
                eliminate: Vec::new(),
                because: self.only_in(&[l], &[cell], bit(place)),
            })
        })
    }

    fn naked_single(&self) -> Option<Step> {
        let cell = self.marks.iter().position(|m| m.count_ones() == 1)?;
        let set = self.marks[cell];
        Some(Step {
            technique: Technique::NakedSingle,
            lines: vec![self.rules.through(cell)[0]],
            cells: vec![cell],
            numbers: set,
            place: set.trailing_zeros() as u8 + 1,
            eliminate: Vec::new(),
            because: self.only(&[cell], set),
        })
    }

    /// Look for a step about how high numbers can go, then for one about how low,
    /// by turning the numbers and the signs upside down. `find` gets what each
    /// square could hold, and the squares higher than each one.
    fn both_ways(&self, find: impl Fn(&[u16], &[Vec<usize>]) -> Option<Step>) -> Option<Step> {
        let flip = |set: u16| set.reverse_bits() >> (16 - self.rules.size);
        [false, true].into_iter().find_map(|down| {
            let marks: Vec<u16> = self.marks.iter().map(|&m| if down { flip(m) } else { m }).collect();
            let mut higher = vec![Vec::new(); marks.len()];
            for s in &self.rules.signs {
                let (low, high) = if down { (s.high, s.low) } else { (s.low, s.high) };
                if marks[low] != 0 && marks[high] != 0 {
                    higher[low].push(high);
                }
            }
            let mut step = find(&marks, &higher)?;
            if down {
                step.numbers = flip(step.numbers);
                for (_, set) in step.eliminate.iter_mut().chain(&mut step.because) {
                    *set = flip(*set);
                }
            }
            Some(step)
        })
    }

    /// The longest run of signs that rules something out.
    fn signs(&self) -> Option<Step> {
        self.both_ways(|marks, higher| {
            let most: Vec<u32> = marks.iter().map(|m| m.checked_ilog2().map_or(0, |b| b + 1)).collect();
            // The most each square can be, given the ones above it, and which of those says so.
            let mut cap = most.clone();
            let mut next = vec![None; cap.len()];
            loop {
                let mut settled = true;
                for (low, highs) in higher.iter().enumerate() {
                    for &high in highs {
                        if cap[high].saturating_sub(1) < cap[low] {
                            (cap[low], next[low], settled) = (cap[high] - 1, Some(high), false);
                        }
                    }
                }
                if settled {
                    break;
                }
            }
            let run = |c: usize| std::iter::successors(Some(c), |&c| next[c]);
            let start = (0..cap.len()).filter(|&c| next[c].is_some()).max_by_key(|&c| run(c).count())?;
            let cells: Vec<usize> = run(start).collect();
            let limit = cells[cells.len() - 1];
            Some(Step {
                technique: Technique::Run,
                lines: Vec::new(),
                numbers: bit(cap[limit] as u8),
                place: 0,
                eliminate: cells.iter().map(|&c| (c, marks[c] & above(cap[c] as u8))).filter(|e| e.1 != 0).collect(),
                because: vec![(limit, self.rules.all() & above(cap[limit] as u8))],
                cells,
            })
        })
    }

    fn between(&self) -> Option<Step> {
        self.both_ways(|marks, higher| {
            higher.iter().enumerate().find_map(|(c, highs)| {
                highs.iter().enumerate().find_map(|(i, &a)| {
                    highs[i + 1..].iter().find_map(|&b| {
                        let top = marks[a].checked_ilog2()?;
                        if !self.rules.sees(a, b) || marks[b].checked_ilog2()? != top {
                            return None;
                        }
                        // Only one of them can have the highest, so the other has at most this.
                        let next = ((marks[a] | marks[b]) & !(1 << top)).checked_ilog2()? as u8 + 1;
                        let out = marks[c] & above(next - 1);
                        if out == 0 || next == 1 {
                            return None;
                        }
                        let past = self.rules.all() & above(next) & !(1 << top);
                        Some(Step {
                            technique: Technique::Between,
                            lines: Vec::new(),
                            cells: vec![c, a, b],
                            numbers: bit(next - 1),
                            place: 0,
                            eliminate: vec![(c, out)],
                            because: vec![(a, past), (b, past)],
                        })
                    })
                })
            })
        })
    }

    /// Finish a step that rules out each of its numbers for its own reasons:
    /// drop the squares that keep theirs, and fill in which numbers and why.
    fn by_number(&self, mut step: Step) -> Step {
        step.eliminate.retain(|e| e.1 != 0);
        step.numbers = step.eliminate.iter().fold(0, |all, e| all | e.1);
        let all = self.rules.all();
        let mut because = vec![0; self.marks.len()];
        for &(c, set) in &step.eliminate {
            for number in numbers(set) {
                match step.technique {
                    Technique::Bar => because[step.cells[1]] |= all & beside(number),
                    Technique::Apart => because[step.cells[1]] |= all & !(beside(number) | bit(number)),
                    _ => {
                        let at = step.cells.iter().position(|&s| s == c).expect("it rules out along itself");
                        for down in [false, true] {
                            // One square that can't take its part is enough.
                            if let Some(way) = self.count(&step.cells, at, number, down) {
                                let missing = |&&(c, set): &&(usize, u16)| self.left(c) & set == 0;
                                let &(c, set) = way.iter().find(missing).expect("it didn't fit");
                                because[c] |= set;
                            }
                        }
                    }
                }
            }
        }
        step.because = because.into_iter().enumerate().filter(|e| e.1 != 0).collect();
        step
    }

    /// What a square can hold, or does.
    fn left(&self, cell: usize) -> u16 {
        if self.values[cell] == 0 { self.marks[cell] } else { bit(self.values[cell]) }
    }

    /// What goes in each of these squares if they count up or down by ones, with
    /// `number` in one of them. `None` if that leaves the grid's numbers.
    fn count(&self, cells: &[usize], at: usize, number: u8, down: bool) -> Option<Vec<(usize, u16)>> {
        let first = if down { number as usize + at } else { (number as usize).checked_sub(at)? };
        let last = if down { first.checked_sub(cells.len() - 1)? } else { first + cells.len() - 1 };
        let fits = |n: usize| (1..=self.rules.size).contains(&n);
        let number = |i: usize| if down { first - i } else { first + i };
        (fits(first) && fits(last)).then(|| cells.iter().enumerate().map(|(i, &c)| (c, bit(number(i) as u8))).collect())
    }

    /// What one side of a gap rules out on the other: a bar if it has one, or
    /// for `Apart`, no bar. A filled square has already had its say.
    fn gap(&self, technique: Technique) -> Option<Step> {
        let gaps = self.rules.gaps.iter().filter(|g| g.bar == (technique == Technique::Bar));
        gaps.flat_map(|g| [g.cells, [g.cells[1], g.cells[0]]].map(|cells| (g, cells))).find_map(|(g, [cell, from])| {
            let left = self.marks[from];
            let out = numbers(self.marks[cell]).filter(|&d| left & !g.ruled_out(d) == 0).fold(0, |set, d| set | bit(d));
            (left != 0 && out != 0).then(|| {
                self.by_number(Step {
                    technique,
                    lines: Vec::new(),
                    cells: vec![cell, from],
                    numbers: out,
                    place: 0,
                    eliminate: vec![(cell, out)],
                    because: Vec::new(),
                })
            })
        })
    }

    fn straight(&self) -> Option<Step> {
        self.straights.iter().find_map(|(line, cells)| {
            let fits = |at: usize, number: u8| {
                let ways = [false, true].into_iter().filter_map(|down| self.count(cells, at, number, down));
                ways.into_iter().any(|way| way.iter().all(|&(c, set)| self.left(c) & set != 0))
            };
            let out = |(at, &c): (usize, &usize)| {
                (c, numbers(self.marks[c]).filter(|&d| !fits(at, d)).fold(0, |set, d| set | bit(d)))
            };
            let eliminate: Vec<_> = cells.iter().enumerate().map(out).filter(|e| e.1 != 0).collect();
            (!eliminate.is_empty()).then(|| {
                self.by_number(Step {
                    technique: Technique::Straight,
                    lines: vec![*line],
                    cells: cells.clone(),
                    numbers: 0,
                    place: 0,
                    eliminate,
                    because: Vec::new(),
                })
            })
        })
    }

    /// `n` squares in a line that hold only `n` numbers between them.
    fn naked_subset(&self, n: usize, technique: Technique) -> Option<Step> {
        (0..self.lines.len()).find_map(|l| {
            let line = &self.lines[l];
            let sets: Vec<u16> = line.iter().map(|&c| self.marks[c]).collect();
            subsets(&sets, n, &mut |chosen, union| {
                let cells = pick(line, chosen);
                let because = self.only(&cells, union);
                let step = Step { technique, lines: vec![l], cells, numbers: union, place: 0, eliminate: Vec::new(), because };
                let targets = self.only_in(&[l], &step.cells, union);
                self.ruling_out(step, targets.into_iter())
            })
        })
    }

    /// `n` numbers that fit in only `n` squares of a line.
    fn hidden_subset(&self, n: usize, technique: Technique) -> Option<Step> {
        (0..self.lines.len()).find_map(|l| {
            let sets: Vec<u16> = (1..=self.rules.size as u8).map(|d| self.places(l, d)).collect();
            subsets(&sets, n, &mut |chosen, union| {
                let cells = pick(&self.lines[l], union);
                let targets = self.only(&cells, chosen);
                let because = self.only_in(&[l], &cells, chosen);
                let step = Step { technique, lines: vec![l], cells, numbers: chosen, place: 0, eliminate: Vec::new(), because };
                self.ruling_out(step, targets.into_iter())
            })
        })
    }

    /// X-wing (`n` = 2) and swordfish (`n` = 3).
    fn fish(&self, n: usize, technique: Technique) -> Option<Step> {
        let size = self.rules.size;
        numbers(self.rules.all()).find_map(|d| {
            [(0, size), (size, 0)].into_iter().find_map(|(base, cover)| {
                let sets: Vec<u16> = (0..size).map(|i| self.places(base + i, d)).collect();
                subsets(&sets, n, &mut |chosen, union| {
                    let at = |set: u16| (0..size).filter(move |i| set >> i & 1 == 1);
                    let lines: Vec<usize> = at(chosen).map(|i| base + i).collect();
                    let covers: Vec<usize> = at(union).map(|i| cover + i).collect();
                    let cells: Vec<usize> = at(chosen).flat_map(|i| pick(&self.lines[base + i], sets[i])).collect();
                    let targets = self.only_in(&covers, &cells, bit(d));
                    let because = self.only_in(&lines, &cells, bit(d));
                    let step = Step { technique, lines, cells, numbers: bit(d), place: 0, eliminate: Vec::new(), because };
                    self.ruling_out(step, targets.into_iter())
                })
            })
        })
    }

    /// Whichever of its two numbers the pivot takes, one of the other two squares
    /// ends up holding the number they share.
    fn wing(&self) -> Option<Step> {
        let two = |c: &usize| self.marks[*c].count_ones() == 2;
        let squares = 0..self.marks.len();
        squares.clone().filter(two).find_map(|pivot| {
            let pairs: Vec<usize> = squares.clone().filter(two).filter(|&c| self.rules.sees(pivot, c)).collect();
            pairs.iter().enumerate().find_map(|(i, &a)| {
                pairs[i + 1..].iter().find_map(|&b| {
                    let (ma, mb) = (self.marks[a], self.marks[b]);
                    let shared = ma & mb;
                    if shared.count_ones() != 1 || self.marks[pivot] != ma ^ mb {
                        return None;
                    }
                    let cells = vec![pivot, a, b];
                    let because = cells.iter().flat_map(|&c| self.only(&[c], self.marks[c])).collect();
                    let targets = squares.clone().filter(|&c| c != pivot && self.rules.sees(c, a) && self.rules.sees(c, b));
                    let step = Step {
                        technique: Technique::XyWing,
                        lines: Vec::new(),
                        cells,
                        numbers: shared,
                        place: 0,
                        eliminate: Vec::new(),
                        because,
                    };
                    self.ruling_out(step, targets.map(|c| (c, shared)))
                })
            })
        })
    }
}

/// Members of a line at the given positions.
fn pick(line: &[usize], positions: u16) -> Vec<usize> {
    line.iter().enumerate().filter(|&(i, _)| positions >> i & 1 == 1).map(|(_, &c)| c).collect()
}

/// Call `found` with each choice of `n` sets (as a bitmask of indices) whose
/// union has exactly `n` members, until it returns something. Empty sets are
/// skipped.
fn subsets(sets: &[u16], n: usize, found: &mut impl FnMut(u16, u16) -> Option<Step>) -> Option<Step> {
    fn go(
        sets: &[u16],
        n: usize,
        from: usize,
        chosen: u16,
        union: u16,
        found: &mut impl FnMut(u16, u16) -> Option<Step>,
    ) -> Option<Step> {
        if chosen.count_ones() as usize == n {
            return if union.count_ones() as usize == n { found(chosen, union) } else { None };
        }
        (from..sets.len()).find_map(|i| {
            let next = union | sets[i];
            if sets[i] == 0 || next.count_ones() as usize > n {
                return None;
            }
            go(sets, n, i + 1, chosen | 1 << i, next, found)
        })
    }
    go(sets, n, 0, 0, 0, found)
}
