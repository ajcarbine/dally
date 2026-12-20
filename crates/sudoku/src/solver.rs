//! A solver that works the way a person does: one named technique at a time,
//! easiest first. None of the techniques assume the solution is unique, so a
//! puzzle this solver finishes has exactly one solution.

use crate::board::{bit, candidates, col, digits, row, sees, square, Marks, Values, HOUSES, PEERS};

/// Techniques in the order the solver tries them, which is also how puzzles
/// are graded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Technique {
    /// A digit has one place left in a house.
    HiddenSingle = 0,
    /// A square has one digit left.
    NakedSingle = 1,
    /// A digit's places in one house all lie in a second house too.
    Locked = 2,
    NakedPair = 3,
    HiddenPair = 4,
    NakedTriple = 5,
    HiddenTriple = 6,
    XWing = 7,
    XyWing = 8,
    Swordfish = 9,
    XyzWing = 10,
}

impl Technique {
    /// Easiest first.
    pub const ALL: [Technique; 11] = {
        use Technique::*;
        [
            HiddenSingle, NakedSingle, Locked, NakedPair, HiddenPair, NakedTriple, HiddenTriple, XWing, XyWing,
            Swordfish, XyzWing,
        ]
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub technique: Technique,
    /// Houses the reasoning happens in, if it has any in particular.
    pub houses: Vec<usize>,
    /// Squares that make up the pattern. For a placement, the square to fill.
    pub cells: Vec<usize>,
    /// Digits the pattern is about.
    pub digits: u16,
    /// Digit that goes in `cells[0]`, or 0 if the step only rules digits out.
    pub place: u8,
    /// Digits ruled out, by square.
    pub eliminate: Vec<(usize, u16)>,
}

#[derive(Clone, Debug)]
pub struct Solver {
    pub values: Values,
    pub marks: Marks,
}

impl Solver {
    pub fn new(values: &Values) -> Self {
        Solver { values: *values, marks: candidates(values) }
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
            for &p in &PEERS[cell] {
                self.marks[p] &= !bit(step.place);
            }
        }
        for &(cell, set) in &step.eliminate {
            self.marks[cell] &= !set;
        }
    }

    /// The easiest step available.
    pub fn next_step(&self, hardest: Technique) -> Option<Step> {
        Technique::ALL.into_iter().take_while(|&t| t <= hardest).find_map(|t| self.find(t))
    }

    /// A step using one particular technique.
    pub fn find(&self, technique: Technique) -> Option<Step> {
        use Technique::*;
        match technique {
            HiddenSingle => self.hidden_single(),
            NakedSingle => self.naked_single(),
            Locked => self.locked(),
            NakedPair => self.naked_subset(2, technique),
            HiddenPair => self.hidden_subset(2, technique),
            NakedTriple => self.naked_subset(3, technique),
            HiddenTriple => self.hidden_subset(3, technique),
            XWing => self.fish(2, technique),
            XyWing => self.wing(2, technique),
            Swordfish => self.fish(3, technique),
            XyzWing => self.wing(3, technique),
        }
    }

    /// Positions (bits 0..9) within a house where `digit` can still go.
    fn places(&self, house: usize, digit: u8) -> u16 {
        let b = bit(digit);
        (0..9).filter(|&i| self.marks[HOUSES[house][i]] & b != 0).fold(0, |set, i| set | 1 << i)
    }

    /// A step that removes `set` from the given squares, if any has some of it.
    fn elimination(
        &self,
        technique: Technique,
        houses: Vec<usize>,
        cells: Vec<usize>,
        digits: u16,
        targets: impl Iterator<Item = (usize, u16)>,
    ) -> Option<Step> {
        let eliminate: Vec<_> =
            targets.map(|(c, set)| (c, self.marks[c] & set)).filter(|&(_, set)| set != 0).collect();
        (!eliminate.is_empty()).then_some(Step { technique, houses, cells, digits, place: 0, eliminate })
    }

    fn hidden_single(&self) -> Option<Step> {
        // Boxes first: they are the easiest to see.
        (18..27).chain(0..18).find_map(|h| {
            // Generation spends most of its time here, so count all nine digits at once.
            let (once, twice) = HOUSES[h].iter().fold((0, 0), |(once, twice), &c| {
                (once | self.marks[c], twice | once & self.marks[c])
            });
            let place = digits(once & !twice).next()?;
            let cell = HOUSES[h].into_iter().find(|&c| self.marks[c] & bit(place) != 0)?;
            Some(Step {
                technique: Technique::HiddenSingle,
                houses: vec![h],
                cells: vec![cell],
                digits: bit(place),
                place,
                eliminate: Vec::new(),
            })
        })
    }

    fn naked_single(&self) -> Option<Step> {
        let cell = (0..81).find(|&c| self.marks[c].count_ones() == 1)?;
        Some(Step {
            technique: Technique::NakedSingle,
            houses: vec![square(cell)],
            cells: vec![cell],
            digits: self.marks[cell],
            place: self.marks[cell].trailing_zeros() as u8 + 1,
            eliminate: Vec::new(),
        })
    }

    fn locked(&self) -> Option<Step> {
        (18..27).chain(0..18).find_map(|h| {
            (1..=9).find_map(|d| {
                let places = self.places(h, d);
                if places == 0 {
                    return None;
                }
                let cells = pick(&HOUSES[h], places);
                let others: &[fn(usize) -> usize] = if h >= 18 { &[row, col] } else { &[square] };
                others.iter().find_map(|house_of| {
                    let other = house_of(cells[0]);
                    if cells.iter().any(|&c| house_of(c) != other) {
                        return None;
                    }
                    let targets = HOUSES[other].iter().filter(|c| !cells.contains(c)).map(|&c| (c, bit(d)));
                    self.elimination(Technique::Locked, vec![h, other], cells.clone(), bit(d), targets)
                })
            })
        })
    }

    /// `n` squares in a house that hold only `n` digits between them.
    fn naked_subset(&self, n: usize, technique: Technique) -> Option<Step> {
        (18..27).chain(0..18).find_map(|h| {
            let sets = HOUSES[h].map(|c| self.marks[c]);
            subsets(&sets, n, &mut |chosen, union| {
                let cells = pick(&HOUSES[h], chosen);
                let targets = HOUSES[h].iter().filter(|c| !cells.contains(c)).map(|&c| (c, union));
                self.elimination(technique, vec![h], cells.clone(), union, targets)
            })
        })
    }

    /// `n` digits that fit in only `n` squares of a house.
    fn hidden_subset(&self, n: usize, technique: Technique) -> Option<Step> {
        (18..27).chain(0..18).find_map(|h| {
            let sets: [u16; 9] = std::array::from_fn(|i| self.places(h, i as u8 + 1));
            subsets(&sets, n, &mut |chosen, union| {
                let cells = pick(&HOUSES[h], union);
                let targets = cells.iter().map(|&c| (c, !chosen));
                self.elimination(technique, vec![h], cells.clone(), chosen, targets)
            })
        })
    }

    /// X-wing (`n` = 2) and swordfish (`n` = 3).
    fn fish(&self, n: usize, technique: Technique) -> Option<Step> {
        (1..=9).find_map(|d| {
            [(0, 9), (9, 0)].into_iter().find_map(|(base, cover)| {
                let sets: [u16; 9] = std::array::from_fn(|i| self.places(base + i, d));
                subsets(&sets, n, &mut |chosen, union| {
                    let lines = (0..9).filter(|i| chosen >> i & 1 == 1);
                    let cells: Vec<_> =
                        lines.clone().flat_map(|i| pick(&HOUSES[base + i], sets[i])).collect();
                    let covers = (0..9).filter(|i| union >> i & 1 == 1).map(|i| cover + i);
                    let targets = covers
                        .flat_map(|h| HOUSES[h])
                        .filter(|c| !cells.contains(c))
                        .map(|c| (c, bit(d)));
                    let houses = lines.map(|i| base + i).collect();
                    self.elimination(technique, houses, cells.clone(), bit(d), targets)
                })
            })
        })
    }

    /// XY-wing (pivot with 2 digits) and XYZ-wing (pivot with 3). Whichever
    /// digit the pivot takes, one of the three squares ends up holding `z`.
    fn wing(&self, pivot_size: u32, technique: Technique) -> Option<Step> {
        (0..81).filter(|&c| self.marks[c].count_ones() == pivot_size).find_map(|pivot| {
            let pairs: Vec<usize> =
                PEERS[pivot].iter().copied().filter(|&c| self.marks[c].count_ones() == 2).collect();
            pairs.iter().enumerate().find_map(|(i, &a)| {
                pairs[i + 1..].iter().find_map(|&b| {
                    let (p, ma, mb) = (self.marks[pivot], self.marks[a], self.marks[b]);
                    let z = ma & mb;
                    let fits = z.count_ones() == 1
                        && if pivot_size == 2 { p == ma ^ mb } else { p == ma | mb };
                    if !fits {
                        return None;
                    }
                    let targets = (0..81)
                        .filter(|&c| sees(c, a) && sees(c, b) && c != pivot)
                        .filter(|&c| pivot_size == 2 || sees(c, pivot))
                        .map(|c| (c, z));
                    self.elimination(technique, Vec::new(), vec![pivot, a, b], z, targets)
                })
            })
        })
    }
}

/// Members of a house at the given positions.
fn pick(house: &[usize; 9], positions: u16) -> Vec<usize> {
    digits(positions).map(|d| house[d as usize - 1]).collect()
}

/// Call `found` with each choice of `n` sets (as a bitmask of indices) whose
/// union has exactly `n` members, until it returns something. Empty sets are
/// skipped.
fn subsets(sets: &[u16; 9], n: usize, found: &mut impl FnMut(u16, u16) -> Option<Step>) -> Option<Step> {
    fn go(
        sets: &[u16; 9],
        n: usize,
        from: usize,
        chosen: u16,
        union: u16,
        found: &mut impl FnMut(u16, u16) -> Option<Step>,
    ) -> Option<Step> {
        if chosen.count_ones() as usize == n {
            return if union.count_ones() as usize == n { found(chosen, union) } else { None };
        }
        (from..9).find_map(|i| {
            let next = union | sets[i];
            if sets[i] == 0 || next.count_ones() as usize > n {
                return None;
            }
            go(sets, n, i + 1, chosen | 1 << i, next, found)
        })
    }
    go(sets, n, 0, 0, 0, found)
}
