//! Playable game state: digits, notes, unlimited undo and redo, checking, and
//! hints. Nothing here keeps score.

use crate::board::{bit, candidates, sees, Marks, Values, ALL, PEERS};
use crate::generator::{generate, Level};
use crate::solver::{Solver, Step};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// A square's contents. Notes stay underneath a digit, so erasing the digit
/// brings them back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    value: u8,
    notes: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Change {
    cell: usize,
    from: Cell,
    to: Cell,
}

/// One thing the player did, however many squares it touched.
type Move = Vec<Change>;

/// A step the player could take next.
#[derive(Clone, Debug)]
pub struct Hint {
    pub step: Step,
    /// What each empty square can hold at the point where the step applies.
    pub marks: Marks,
}

#[derive(Clone, Debug)]
pub struct Game {
    level: Level,
    givens: Values,
    solution: Values,
    cells: [Cell; 81],
    undo: Vec<Move>,
    redo: Vec<Move>,
}

impl Game {
    pub fn new(level: Level, seed: u64) -> Self {
        let puzzle = generate(level, &mut Rng::new(seed));
        Game {
            level,
            givens: puzzle.givens,
            solution: puzzle.solution,
            cells: puzzle.givens.map(|value| Cell { value, notes: 0 }),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn level(&self) -> Level {
        self.level
    }
    pub fn givens(&self) -> &Values {
        &self.givens
    }
    pub fn solution(&self) -> &Values {
        &self.solution
    }
    pub fn values(&self) -> Values {
        self.cells.map(|c| c.value)
    }
    /// Notes as the player sees them: none on a square that holds a digit.
    pub fn notes(&self) -> Marks {
        self.cells.map(|c| if c.value == 0 { c.notes } else { 0 })
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn solved(&self) -> bool {
        self.values() == self.solution
    }

    /// Squares the player may write in.
    fn open(&self, cells: &[usize]) -> Vec<usize> {
        if self.solved() {
            return Vec::new();
        }
        cells.iter().copied().filter(|&c| c < 81 && self.givens[c] == 0).collect()
    }

    /// Switch to a new state as one undoable move. Returns whether it differed.
    fn commit(&mut self, next: [Cell; 81]) -> bool {
        let changes: Move = (0..81)
            .filter(|&c| self.cells[c] != next[c])
            .map(|cell| Change { cell, from: self.cells[cell], to: next[cell] })
            .collect();
        if changes.is_empty() {
            return false;
        }
        self.cells = next;
        self.undo.push(changes);
        self.redo.clear();
        true
    }

    /// Put a digit in a square, or take it out if it's already there. With
    /// `tidy`, the digit also comes out of the notes it rules out.
    pub fn place(&mut self, cell: usize, digit: u8, tidy: bool) -> bool {
        if self.open(&[cell]).is_empty() || !(1..=9).contains(&digit) {
            return false;
        }
        let mut next = self.cells;
        if next[cell].value == digit {
            next[cell].value = 0;
        } else {
            next[cell].value = digit;
            if tidy {
                for &p in &PEERS[cell] {
                    next[p].notes &= !bit(digit);
                }
            }
        }
        self.commit(next)
    }

    /// Add a note to every empty square given, or remove it if they all have it.
    pub fn toggle_note(&mut self, cells: &[usize], digit: u8) -> bool {
        if !(1..=9).contains(&digit) {
            return false;
        }
        let mut targets = self.open(cells);
        targets.retain(|&c| self.cells[c].value == 0);
        let remove = targets.iter().all(|&c| self.cells[c].notes & bit(digit) != 0);
        let mut next = self.cells;
        for c in targets {
            if remove {
                next[c].notes &= !bit(digit);
            } else {
                next[c].notes |= bit(digit);
            }
        }
        self.commit(next)
    }

    /// Erase the digits in these squares, or their notes if there are no digits.
    pub fn erase(&mut self, cells: &[usize]) -> bool {
        let targets = self.open(cells);
        let has_digit = targets.iter().any(|&c| self.cells[c].value != 0);
        let mut next = self.cells;
        for c in targets {
            if has_digit {
                next[c].value = 0;
            } else {
                next[c].notes = 0;
            }
        }
        self.commit(next)
    }

    /// Note down everything the rules allow in every empty square.
    pub fn fill_notes(&mut self) -> bool {
        let marks = candidates(&self.values());
        let mut next = self.cells;
        for c in 0..81 {
            if next[c].value == 0 {
                next[c].notes = marks[c];
            }
        }
        self.commit(next)
    }

    /// Back to the printed puzzle. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(self.givens.map(|value| Cell { value, notes: 0 }))
    }

    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(changes) = self.undo.pop() else { return Vec::new() };
        for c in &changes {
            self.cells[c.cell] = c.from;
        }
        let cells = changes.iter().map(|c| c.cell).collect();
        self.redo.push(changes);
        cells
    }

    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(changes) = self.redo.pop() else { return Vec::new() };
        for c in &changes {
            self.cells[c.cell] = c.to;
        }
        let cells = changes.iter().map(|c| c.cell).collect();
        self.undo.push(changes);
        cells
    }

    /// Squares whose digit appears twice in a row, column, or box.
    pub fn clashes(&self) -> Vec<usize> {
        let v = self.values();
        (0..81).filter(|&a| v[a] != 0 && (0..81).any(|b| sees(a, b) && v[a] == v[b])).collect()
    }

    /// Squares whose digit isn't the solution's.
    pub fn mistakes(&self) -> Vec<usize> {
        (0..81).filter(|&c| self.cells[c].value != 0 && self.cells[c].value != self.solution[c]).collect()
    }

    /// The easiest next step. Eliminations the player's notes already reflect
    /// are taken as read. `None` when solved, or while a digit is wrong, since
    /// nothing sound follows from a mistake.
    pub fn hint(&self) -> Option<Hint> {
        if !self.mistakes().is_empty() {
            return None;
        }
        let mut solver = Solver::new(&self.values());
        loop {
            let step = solver.next_step(Level::Expert.hardest())?;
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
    }

    /// Take the step `hint` describes: place the digit, or update the notes.
    pub fn apply_hint(&mut self, tidy: bool) -> bool {
        let Some(Hint { step, marks }) = self.hint() else { return false };
        if step.place != 0 {
            return self.place(step.cells[0], step.place, tidy);
        }
        let mut next = self.cells;
        for (c, set) in step.eliminate {
            let notes = if next[c].notes == 0 { marks[c] } else { next[c].notes };
            next[c].notes = notes & !set;
        }
        self.commit(next)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        fn put_cell(out: &mut Vec<u8>, c: Cell) {
            out.push(c.value);
            out.extend(c.notes.to_le_bytes());
        }
        let mut out = vec![SAVE_VERSION, self.level as u8];
        out.extend(self.givens);
        out.extend(self.solution);
        for c in self.cells {
            put_cell(&mut out, c);
        }
        for moves in [&self.undo, &self.redo] {
            out.extend((moves.len() as u32).to_le_bytes());
            for m in moves {
                out.push(m.len() as u8);
                for c in m {
                    out.push(c.cell as u8);
                    put_cell(&mut out, c.from);
                    put_cell(&mut out, c.to);
                }
            }
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        if r.byte()? != SAVE_VERSION {
            return None;
        }
        let level = Level::from_u8(r.byte()?)?;
        let givens: Values = r.take(81)?.try_into().ok()?;
        let solution: Values = r.take(81)?.try_into().ok()?;
        let valid = (0..81).all(|c| {
            (1..=9).contains(&solution[c])
                && (givens[c] == 0 || givens[c] == solution[c])
                && PEERS[c].iter().all(|&p| solution[p] != solution[c])
        });
        if !valid {
            return None;
        }
        let mut cells = [Cell::default(); 81];
        for (c, cell) in cells.iter_mut().enumerate() {
            *cell = r.cell()?;
            if givens[c] != 0 && cell.value != givens[c] {
                return None;
            }
        }
        let undo = r.moves(&givens)?;
        let redo = r.moves(&givens)?;
        r.0.is_empty().then_some(Game { level, givens, solution, cells, undo, redo })
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn cell(&mut self) -> Option<Cell> {
        let value = self.byte()?;
        let notes = u16::from_le_bytes(self.take(2)?.try_into().ok()?);
        (value <= 9 && notes <= ALL).then_some(Cell { value, notes })
    }
    fn moves(&mut self, givens: &Values) -> Option<Vec<Move>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n)
            .map(|_| {
                (0..self.byte()?)
                    .map(|_| {
                        let cell = self.byte()? as usize;
                        let change = Change { cell, from: self.cell()?, to: self.cell()? };
                        // Only notes under a given may change, never the given itself.
                        let ok = cell < 81
                            && (givens[cell] == 0
                                || (change.from.value == givens[cell] && change.to.value == givens[cell]));
                        ok.then_some(change)
                    })
                    .collect()
            })
            .collect()
    }
}
