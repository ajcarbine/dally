//! Playable game state: links, chain letters, unlimited undo and redo,
//! checking, and hints. Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::grid::{Grid, NONE};
use crate::solver::{Position, Step};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;
const SIZES: std::ops::RangeInclusive<usize> = 4..=7;

/// Why a link wasn't made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Refusal {
    /// The arrow doesn't point there, or one of the squares is taken.
    NotAllowed = 1,
    /// There aren't enough numbers free for the squares it would join.
    NoRoom = 2,
}

/// What a square says: its number, or its chain's letter and its place there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Label {
    pub number: u8,
    pub letter: u8,
    pub place: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Conflict {
    None = 0,
    /// It would leave consecutive numbers that can't connect.
    Clash = 1,
    /// The numbers have no room, so `link` would refuse it.
    NoRoom = 2,
}

/// A square whose label a link would change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub cell: usize,
    /// Blank if the numbers would run out before 1.
    pub label: Label,
    /// This square is part of the conflict.
    pub bad: bool,
}

/// What the board would say if a link were made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub changes: Vec<Change>,
    pub conflict: Conflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    /// The square each square leads to, or `NONE`.
    next: Vec<u8>,
    /// The letter of each chain without a number, from 1. 0 elsewhere.
    letters: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    state: State,
    undo: Vec<State>,
    redo: Vec<State>,
}

impl Game {
    /// A `size` × `size` puzzle. See `generate` for `corners`.
    pub fn new(size: usize, corners: bool, seed: u64) -> Self {
        let size = size.clamp(*SIZES.start(), *SIZES.end());
        let puzzle = generate(size, size, corners, &mut Rng::new(seed));
        let state = start(&puzzle);
        Game { puzzle, state, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn next(&self) -> &[u8] {
        &self.state.next
    }
    pub fn letters(&self) -> &[u8] {
        &self.state.letters
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn solved(&self) -> bool {
        self.position().solved()
    }

    pub fn position(&self) -> Position<'_> {
        read(&self.puzzle, &self.state.next).expect("only legal links are ever made")
    }

    /// How far along its chain each square is, from 0.
    pub fn places(&self) -> Vec<u8> {
        let mut out = vec![0; self.puzzle.grid.len()];
        for chain in &self.position().chains {
            for (k, &c) in chain.iter().enumerate() {
                out[c] = k as u8;
            }
        }
        out
    }

    /// Switch to new links as one undoable move. Returns whether they differed.
    fn commit(&mut self, next: Vec<u8>) -> bool {
        if next == self.state.next {
            return false;
        }
        let letters = letter(&self.puzzle, &next, &self.state.letters);
        self.undo.push(std::mem::replace(&mut self.state, State { next, letters }));
        self.redo.clear();
        true
    }

    /// Link two squares. If that puts consecutive numbers in line with each
    /// other, they're linked as well.
    pub fn link(&mut self, from: usize, to: usize) -> Result<(), Refusal> {
        let n = self.puzzle.grid.len();
        let position = self.position();
        if from >= n || to >= n || !position.allows(from, to) {
            return Err(Refusal::NotAllowed);
        }
        if !position.fits(from, to) {
            return Err(Refusal::NoRoom);
        }
        let mut next = self.state.next.clone();
        next[from] = to as u8;
        // Only this chain's ends: links the player undid elsewhere stay undone.
        loop {
            let position = read(&self.puzzle, &next).expect("a link that fits is legal");
            let chain = &position.chains[position.chain[from]];
            let (head, tail) = (chain[0], chain[chain.len() - 1]);
            let (first, last) = (position.numbers[head] as usize, position.numbers[tail] as usize);
            let joins = |a: Option<usize>, b: Option<usize>| a.zip(b).filter(|&(a, b)| position.allows(a, b));
            let before = if first > 1 { joins(position.find(first - 1), Some(head)) } else { None };
            let after = if last > 0 { joins(Some(tail), position.find(last + 1)) } else { None };
            match before.or(after) {
                Some((a, b)) => next[a] = b as u8,
                None => break,
            }
        }
        self.commit(next);
        Ok(())
    }

    /// What `link` would do. `None` if the rules don't allow it.
    pub fn preview(&self, from: usize, to: usize) -> Option<Preview> {
        let n = self.puzzle.grid.len();
        let position = self.position();
        if from >= n || to >= n || !position.allows(from, to) {
            return None;
        }
        let mut after = self.clone();
        if after.link(from, to).is_err() {
            // One end has a number, or there'd be room. Count on through the other's chain.
            let (a, b) = (position.numbers[from] as usize, position.numbers[to] as usize);
            let chain = &position.chains[position.chain[if a != 0 { to } else { from }]];
            let changes = chain.iter().enumerate().map(|(k, &cell)| {
                let number = if a != 0 { a + 1 + k } else { (b + k).saturating_sub(chain.len()) };
                let bad = number == 0 || number > n || position.find(number).is_some();
                Change { cell, label: Label { number: number as u8, ..Label::default() }, bad }
            });
            return Some(Preview { changes: changes.collect(), conflict: Conflict::NoRoom });
        }
        let (old, new) = (self.labels(), after.labels());
        let before = self.clashes();
        let clashes: Vec<usize> = after.clashes().into_iter().filter(|c| !before.contains(c)).collect();
        let changes = (0..n)
            .filter(|&c| old[c] != new[c] || clashes.contains(&c))
            .map(|cell| Change { cell, label: new[cell], bad: clashes.contains(&cell) });
        let conflict = if clashes.is_empty() { Conflict::None } else { Conflict::Clash };
        Some(Preview { changes: changes.collect(), conflict })
    }

    /// What every square says.
    pub fn labels(&self) -> Vec<Label> {
        let (numbers, places) = (self.position().numbers, self.places());
        (0..numbers.len())
            .map(|c| Label { number: numbers[c], letter: self.state.letters[c], place: places[c] })
            .collect()
    }

    /// The link `cut` would take away, as the square it starts from: the one
    /// out of `cell`, else the one into it. Links between printed numbers stay.
    pub fn cuttable(&self, cell: usize) -> Option<usize> {
        let g = &self.puzzle.givens;
        let next = &self.state.next;
        if cell >= next.len() || self.solved() {
            return None;
        }
        let into = next.iter().position(|&to| to as usize == cell);
        [Some(cell), into]
            .into_iter()
            .flatten()
            .find(|&from| next[from] != NONE && (g[from] == 0 || g[next[from] as usize] == 0))
    }

    pub fn cut(&mut self, cell: usize) -> bool {
        let Some(from) = self.cuttable(cell) else { return false };
        let mut next = self.state.next.clone();
        next[from] = NONE;
        self.commit(next)
    }

    /// Take away every link that `mistakes` lists.
    pub fn cut_mistakes(&mut self) -> bool {
        let mut next = self.state.next.clone();
        for c in self.mistakes() {
            next[c] = NONE;
        }
        self.commit(next)
    }

    /// Back to the printed puzzle. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(start(&self.puzzle).next)
    }

    /// Returns the squares whose links changed.
    pub fn undo(&mut self) -> Vec<usize> {
        let Some(state) = self.undo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.state, state);
        let changed = differences(&old.next, &self.state.next);
        self.redo.push(old);
        changed
    }

    /// Returns the squares whose links changed.
    pub fn redo(&mut self) -> Vec<usize> {
        let Some(state) = self.redo.pop() else { return Vec::new() };
        let old = std::mem::replace(&mut self.state, state);
        let changed = differences(&old.next, &self.state.next);
        self.undo.push(old);
        changed
    }

    /// Squares holding consecutive numbers where the first doesn't point at
    /// the second.
    pub fn clashes(&self) -> Vec<usize> {
        let p = self.position();
        (1..self.puzzle.grid.len())
            .filter_map(|k| p.find(k).zip(p.find(k + 1)))
            .filter(|&(a, b)| !self.puzzle.grid.points(a, b))
            .flat_map(|(a, b)| [a, b])
            .collect()
    }

    /// Squares whose link isn't the solution's.
    pub fn mistakes(&self) -> Vec<usize> {
        let s = &self.puzzle.solution;
        let next = &self.state.next;
        (0..next.len()).filter(|&c| next[c] != NONE && s[next[c] as usize] != s[c] + 1).collect()
    }

    /// The easiest next link. `None` when solved, or while a link is wrong,
    /// since nothing sound follows from a mistake.
    pub fn hint(&self) -> Option<Step> {
        if !self.mistakes().is_empty() {
            return None;
        }
        self.position().step().ok().flatten()
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let Puzzle { grid, givens, solution } = &self.puzzle;
        let mut out = vec![SAVE_VERSION, grid.w as u8, grid.h as u8];
        for part in [&grid.dirs, givens, solution, &self.state.next, &self.state.letters] {
            out.extend(part);
        }
        for states in [&self.undo, &self.redo] {
            out.extend((states.len() as u32).to_le_bytes());
            for s in states {
                out.extend(&s.next);
                out.extend(&s.letters);
            }
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[version, w, h] = r.take(3)? else { return None };
        let (w, h) = (w as usize, h as usize);
        if version != SAVE_VERSION || !SIZES.contains(&w) || !SIZES.contains(&h) {
            return None;
        }
        let n = w * h;
        let dirs = r.take(n)?.to_vec();
        let givens = r.take(n)?.to_vec();
        let solution = r.take(n)?.to_vec();
        if dirs.iter().any(|&d| d > 7) {
            return None;
        }
        let puzzle = Puzzle { grid: Grid { w, h, dirs }, givens, solution };
        if !sound(&puzzle) {
            return None;
        }
        let state = r.state(&puzzle)?;
        let undo = r.states(&puzzle)?;
        let redo = r.states(&puzzle)?;
        r.0.is_empty().then_some(Game { puzzle, state, undo, redo })
    }
}

fn read<'a>(puzzle: &'a Puzzle, next: &[u8]) -> Option<Position<'a>> {
    Position::new(&puzzle.grid, &puzzle.givens, next)
}

/// A new board: only printed numbers that follow on from each other are linked.
fn start(puzzle: &Puzzle) -> State {
    let g = &puzzle.givens;
    let n = g.len();
    let next = (0..n)
        .map(|a| (0..n).find(|&b| g[a] != 0 && g[b] == g[a] + 1).map_or(NONE, |b| b as u8))
        .collect();
    State { next, letters: vec![0; n] }
}

/// The solution is a path along the arrows, and the givens come from it.
fn sound(puzzle: &Puzzle) -> bool {
    let Puzzle { grid, givens, solution } = puzzle;
    let n = grid.len();
    let mut at = vec![usize::MAX; n + 1];
    for (c, &k) in solution.iter().enumerate() {
        if k == 0 || k as usize > n || at[k as usize] != usize::MAX {
            return false;
        }
        at[k as usize] = c;
    }
    (1..n).all(|k| grid.points(at[k], at[k + 1]))
        && (0..n).all(|c| givens[c] == 0 || givens[c] == solution[c])
        && givens[at[1]] != 0
        && givens[at[n]] != 0
}

/// Letters for the chains without a number. Each keeps the letter most of it
/// had. If two want the same one, the chain with more of it wins.
fn letter(puzzle: &Puzzle, next: &[u8], old: &[u8]) -> Vec<u8> {
    let position = read(puzzle, next).expect("only legal links are ever made");
    let mut claims: Vec<(usize, u8, &Vec<usize>)> = position
        .chains
        .iter()
        .filter(|chain| chain.len() > 1 && position.numbers[chain[0]] == 0)
        .map(|chain| {
            let count = |l: u8| chain.iter().filter(|&&c| old[c] == l).count();
            // The first of equals, so a chain joined on the end takes the front's letter.
            let best = chain.iter().map(|&c| old[c]).filter(|&l| l != 0).rev().max_by_key(|&l| count(l));
            best.map_or((0, 0, chain), |l| (count(l), l, chain))
        })
        .collect();
    claims.sort_by_key(|&(count, ..)| std::cmp::Reverse(count));

    let mut letters = vec![0; next.len()];
    let mut used = Vec::new();
    let mut waiting = Vec::new();
    for (_, l, chain) in claims {
        if l == 0 || used.contains(&l) {
            waiting.push(chain);
        } else {
            used.push(l);
            chain.iter().for_each(|&c| letters[c] = l);
        }
    }
    for chain in waiting {
        let l = (1..).find(|l| !used.contains(l)).expect("there are more letters than chains");
        used.push(l);
        chain.iter().for_each(|&c| letters[c] = l);
    }
    letters
}

fn differences(a: &[u8], b: &[u8]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..a.len())
        .filter(|&c| a[c] != b[c])
        .flat_map(|c| [c as u8, a[c], b[c]])
        .filter(|&c| c != NONE)
        .map(usize::from)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn state(&mut self, puzzle: &Puzzle) -> Option<State> {
        let n = puzzle.grid.len();
        let next = self.take(n)?.to_vec();
        let letters = self.take(n)?.to_vec();
        read(puzzle, &next)?;
        // Letters that are in order come out of `letter` as they went in.
        let ok = letters.iter().all(|&l| l <= 26) && letter(puzzle, &next, &letters) == letters;
        ok.then_some(State { next, letters })
    }
    fn states(&mut self, puzzle: &Puzzle) -> Option<Vec<State>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.state(puzzle)).collect()
    }
}
