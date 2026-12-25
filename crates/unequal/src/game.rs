//! Playable game state: numbers, notes, unlimited undo and redo, checking, and
//! hints. Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::rules::{bit, Mode, Rules, Sign, SIZES};
use crate::solver::{Level, Solver, Step, Technique};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;
/// The mode is saved in one byte with the level.
const MODE_SHIFT: u8 = 4;

/// A square's contents. Notes stay underneath a number, so erasing the number
/// brings them back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    value: u8,
    notes: u16,
}

/// A step the player could take next.
#[derive(Clone, Debug)]
pub struct Hint {
    pub step: Step,
    /// What each empty square can hold at the point where the step applies.
    pub marks: Vec<u16>,
}

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    cells: Vec<Cell>,
    undo: Vec<Vec<Cell>>,
    redo: Vec<Vec<Cell>>,
}

impl Game {
    /// `None` if the size is out of range.
    pub fn new(size: usize, mode: Mode, level: Level, seed: u64) -> Option<Self> {
        if !SIZES.contains(&size) {
            return None;
        }
        let puzzle = generate(size, mode, level, &mut Rng::new(seed));
        Some(Game { cells: printed(&puzzle), puzzle, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn rules(&self) -> &Rules {
        &self.puzzle.rules
    }
    pub fn values(&self) -> Vec<u8> {
        self.cells.iter().map(|c| c.value).collect()
    }
    /// Notes as the player sees them: none on a square that holds a number.
    pub fn notes(&self) -> Vec<u16> {
        self.cells.iter().map(|c| if c.value == 0 { c.notes } else { 0 }).collect()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn solved(&self) -> bool {
        self.cells.iter().zip(&self.puzzle.solution).all(|(c, &s)| c.value == s)
    }

    fn in_range(&self, number: u8) -> bool {
        (1..=self.rules().size).contains(&(number as usize))
    }
    /// Squares the player may write in.
    fn open(&self, cells: &[usize]) -> Vec<usize> {
        if self.solved() {
            return Vec::new();
        }
        cells.iter().copied().filter(|&c| self.puzzle.givens.get(c) == Some(&0)).collect()
    }

    /// Switch to a new state as one undoable move. Returns whether it differed.
    fn commit(&mut self, cells: Vec<Cell>) -> bool {
        if cells == self.cells {
            return false;
        }
        self.undo.push(std::mem::replace(&mut self.cells, cells));
        self.redo.clear();
        true
    }

    /// Put a number in a square, or take it out if it's already there. With
    /// `tidy`, the notes it rules out go too, by line and by sign.
    pub fn place(&mut self, cell: usize, number: u8, tidy: bool) -> bool {
        if self.open(&[cell]).is_empty() || !self.in_range(number) {
            return false;
        }
        let mut next = self.cells.clone();
        if next[cell].value == number {
            next[cell].value = 0;
        } else {
            next[cell].value = number;
            if tidy {
                for (c, set) in self.rules().ruled_out(cell, number) {
                    next[c].notes &= !set;
                }
            }
        }
        self.commit(next)
    }

    /// Add a note to every empty square given, or remove it if they all have it.
    pub fn toggle_note(&mut self, cells: &[usize], number: u8) -> bool {
        if !self.in_range(number) {
            return false;
        }
        let mut targets = self.open(cells);
        targets.retain(|&c| self.cells[c].value == 0);
        let remove = targets.iter().all(|&c| self.cells[c].notes & bit(number) != 0);
        let mut next = self.cells.clone();
        for c in targets {
            if remove {
                next[c].notes &= !bit(number);
            } else {
                next[c].notes |= bit(number);
            }
        }
        self.commit(next)
    }

    /// Erase the numbers in these squares, or their notes if there are no numbers.
    pub fn erase(&mut self, cells: &[usize]) -> bool {
        let targets = self.open(cells);
        let has_number = targets.iter().any(|&c| self.cells[c].value != 0);
        let mut next = self.cells.clone();
        for c in targets {
            if has_number {
                next[c].value = 0;
            } else {
                next[c].notes = 0;
            }
        }
        self.commit(next)
    }

    /// Note down every number that wouldn't break a rule, in every empty square.
    pub fn fill_notes(&mut self) -> bool {
        let marks = self.rules().candidates(&self.values());
        let mut next = self.cells.clone();
        for (cell, notes) in next.iter_mut().zip(marks).filter(|(c, _)| c.value == 0) {
            cell.notes = notes;
        }
        self.commit(next)
    }

    /// Back to the printed puzzle. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(printed(&self.puzzle))
    }

    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(cells) = self.undo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.cells, cells);
        let changed = differences(&old, &self.cells);
        self.redo.push(old);
        changed
    }

    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(cells) = self.redo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.cells, cells);
        let changed = differences(&old, &self.cells);
        self.undo.push(old);
        changed
    }

    /// Squares whose number appears twice in a row or column.
    pub fn clashes(&self) -> Vec<usize> {
        let v = self.values();
        (0..v.len()).filter(|&a| v[a] != 0 && (0..v.len()).any(|b| self.rules().sees(a, b) && v[a] == v[b])).collect()
    }

    /// Signs that can't be true, or gaps in Adjacent, as positions in the list of them.
    pub fn broken(&self) -> Vec<usize> {
        self.rules().broken(&self.values())
    }

    /// Squares whose number isn't the solution's.
    pub fn mistakes(&self) -> Vec<usize> {
        let s = &self.puzzle.solution;
        (0..s.len()).filter(|&c| self.cells[c].value != 0 && self.cells[c].value != s[c]).collect()
    }

    /// The next step on the way to the easiest number to fill in. Steps the
    /// player's notes already reflect are taken as read. `None` when solved, or
    /// while a number is wrong, since nothing sound follows from a mistake.
    pub fn hint(&self) -> Option<Hint> {
        if self.solved() || !self.mistakes().is_empty() {
            return None;
        }
        let mut solver = Solver::new(self.rules(), &self.values());
        for step in solver.path(Technique::Swordfish)? {
            // A square with no notes tells us nothing about what the player has ruled out.
            let news = step.eliminate.iter().any(|&(c, set)| {
                let notes = self.cells[c].notes;
                notes == 0 || notes & set != 0
            });
            if step.place != 0 || news {
                return Some(Hint { step, marks: solver.marks });
            }
            solver.apply(&step);
        }
        None
    }

    /// Take the step `hint` describes: place the number, or update the notes.
    pub fn apply_hint(&mut self, tidy: bool) -> bool {
        let Some(Hint { step, marks }) = self.hint() else { return false };
        if step.place != 0 {
            return self.place(step.cells[0], step.place, tidy);
        }
        let mut next = self.cells.clone();
        for (c, set) in step.eliminate {
            let notes = if next[c].notes == 0 { marks[c] } else { next[c].notes };
            next[c].notes = notes & !set;
        }
        self.commit(next)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        fn put(out: &mut Vec<u8>, cells: &[Cell]) {
            // Seven numbers at most, so the notes fit in a byte.
            out.extend(cells.iter().flat_map(|c| [c.value, c.notes as u8]));
        }
        let Puzzle { rules, level, givens, solution } = &self.puzzle;
        // The bars follow from the solution, so all that's kept is that there are some.
        let kind = *level as u8 | (rules.mode() as u8) << MODE_SHIFT;
        let mut out = vec![SAVE_VERSION, rules.size as u8, kind];
        out.extend(givens);
        out.extend(solution);
        out.push(rules.signs.len() as u8);
        out.extend(rules.signs.iter().flat_map(|s| [s.low as u8, s.high as u8]));
        put(&mut out, &self.cells);
        for moves in [&self.undo, &self.redo] {
            out.extend((moves.len() as u32).to_le_bytes());
            for cells in moves {
                put(&mut out, cells);
            }
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[SAVE_VERSION, size, kind] = r.take(3)? else { return None };
        let (mode, level) = (Mode::from_u8(kind >> MODE_SHIFT)?, Level::from_u8(kind & ((1 << MODE_SHIFT) - 1))?);
        let size = size as usize;
        if !SIZES.contains(&size) {
            return None;
        }
        let squares = size * size;
        let givens = r.take(squares)?.to_vec();
        let solution = r.take(squares)?.to_vec();
        let count = r.take(1)?[0] as usize;
        let signs = r.take(count * 2)?.chunks(2).map(|s| Sign { low: s[0] as usize, high: s[1] as usize }).collect();
        let rules = match mode {
            Mode::Unequal => Rules { signs, size, ..Rules::default() },
            Mode::Adjacent if count == 0 => Rules::new(size, mode, &solution),
            Mode::Adjacent => return None,
        };
        let valid = solution.iter().all(|s| (1..=size).contains(&(*s as usize)))
            && givens.iter().zip(&solution).all(|(&g, &s)| g == 0 || g == s)
            && rules.signs.iter().all(|s| {
                s.low < squares && s.high < squares && rules.touch(s.low, s.high) && solution[s.low] < solution[s.high]
            })
            && (0..squares).all(|a| (0..a).all(|b| !rules.sees(a, b) || solution[a] != solution[b]));
        if !valid {
            return None;
        }
        let puzzle = Puzzle { rules, level, givens, solution };
        let cells = r.cells(&puzzle)?;
        let undo = r.moves(&puzzle)?;
        let redo = r.moves(&puzzle)?;
        r.0.is_empty().then_some(Game { puzzle, cells, undo, redo })
    }
}

/// The puzzle before anything is filled in.
fn printed(puzzle: &Puzzle) -> Vec<Cell> {
    puzzle.givens.iter().map(|&value| Cell { value, notes: 0 }).collect()
}

fn differences(a: &[Cell], b: &[Cell]) -> Vec<usize> {
    (0..a.len()).filter(|&c| a[c] != b[c]).collect()
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn cells(&mut self, puzzle: &Puzzle) -> Option<Vec<Cell>> {
        let data = self.take(puzzle.givens.len() * 2)?;
        let cell = |(c, &given): (&[u8], &u8)| {
            let cell = Cell { value: c[0], notes: c[1] as u16 };
            let ok = cell.value as usize <= puzzle.rules.size
                && cell.notes & !puzzle.rules.all() == 0
                && (given == 0 || cell.value == given);
            ok.then_some(cell)
        };
        data.chunks(2).zip(&puzzle.givens).map(cell).collect()
    }
    fn moves(&mut self, puzzle: &Puzzle) -> Option<Vec<Vec<Cell>>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.cells(puzzle)).collect()
    }
}
