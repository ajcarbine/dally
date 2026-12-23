//! Playable game state: shooting, swapping, the ceiling, unlimited undo and
//! redo, and hints. Nothing here keeps score.

use crate::board::{exists, neighbors, row_len, Board, Trace, CELLS, LIMIT, ROWS, SHOOTER, WIDTH};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 2;

/// How a level's boards are dealt.
struct Level {
    rows: usize,
    colors: u8,
    /// How often, in percent, a bubble copies one beside it.
    clumps: usize,
    /// How many shots can pop nothing before the ceiling lowers by a row. 0 if
    /// it never does.
    patience: u8,
    /// How wide a bubble is while it moves. The smaller it is, the less exact
    /// the aim through a gap has to be.
    size: f64,
}

const LEVELS: [Level; 3] = [
    Level { rows: 6, colors: 4, clumps: 20, patience: 0, size: 0.7 },
    Level { rows: 8, colors: 5, clumps: 20, patience: 5, size: 0.75 },
    Level { rows: 8, colors: 6, clumps: 0, patience: 5, size: 0.8 },
];

/// Degrees between the shots a hint considers.
const SWEEP: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    board: Board,
    /// The bubble to shoot, then the one after it. 0 once the board is clear.
    hand: [u8; 2],
    /// How many bubbles have been dealt. It picks the next one, so undoing and
    /// shooting again deals the same.
    dealt: u32,
    /// Shots that popped nothing since the ceiling last moved.
    misses: u8,
    /// Rows the ceiling has come down.
    lowered: u8,
}

impl State {
    /// The ceiling has pushed a bubble past the last row.
    fn over(&self) -> bool {
        self.board.depth() + self.lowered as usize > ROWS
    }
}

/// What a shot did.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub color: u8,
    pub path: Vec<(f64, f64)>,
    pub cell: usize,
    pub popped: Vec<usize>,
    pub dropped: Vec<usize>,
    /// The ceiling came down a row after it.
    pub lowered: bool,
}

/// A good shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    pub degrees: f64,
    /// It's for the next bubble, so swap first.
    pub swap: bool,
    /// How many bubbles it clears, the one shot included.
    pub clears: usize,
    /// How many of its color it would join, itself included.
    pub group: usize,
}

#[derive(Clone, Debug)]
pub struct Game {
    level: u8,
    seed: u64,
    start: State,
    state: State,
    undo: Vec<State>,
    redo: Vec<State>,
}

impl Game {
    /// `level` is 0 to 2, easiest first.
    pub fn new(level: u8, seed: u64) -> Self {
        let level = level.min(LEVELS.len() as u8 - 1);
        let Level { rows, colors, clumps, .. } = LEVELS[level as usize];
        let mut rng = Rng::new(seed);
        let mut board = Board([0; CELLS]);
        for cell in (0..rows * WIDTH).filter(|&c| c % WIDTH < row_len(c / WIDTH)) {
            let beside: Vec<u8> = neighbors(cell).map(|c| board.0[c]).filter(|&k| k != 0).collect();
            board.0[cell] = if !beside.is_empty() && rng.below(100) < clumps {
                beside[rng.below(beside.len())]
            } else {
                1 + rng.below(colors as usize) as u8
            };
        }
        let mut start = State { board, hand: [0; 2], dealt: 0, misses: 0, lowered: 0 };
        refill(&mut start, seed);
        Game { level, seed, start, state: start, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn board(&self) -> &Board {
        &self.state.board
    }
    /// The bubble to shoot, then the one after it.
    pub fn hand(&self) -> [u8; 2] {
        self.state.hand
    }
    /// Rows the ceiling has come down.
    pub fn lowered(&self) -> usize {
        self.state.lowered as usize
    }
    /// Shots that popped nothing since it last moved, and how many it takes to
    /// lower it. The second is 0 if nothing does.
    pub fn misses(&self) -> (u8, u8) {
        (self.state.misses, self.patience())
    }
    fn patience(&self) -> u8 {
        LEVELS[self.level as usize].patience
    }
    /// How wide a bubble is while it moves.
    pub fn size(&self) -> f64 {
        LEVELS[self.level as usize].size
    }
    fn trace(&self, degrees: f64) -> Trace {
        self.state.board.trace(degrees, self.lowered(), self.size())
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn solved(&self) -> bool {
        self.state.board.is_empty()
    }

    /// A bubble is past the last row, or no shot fits above it. Undo is the
    /// way on.
    pub fn stuck(&self) -> bool {
        !self.solved() && (self.state.over() || sweep().all(|d| self.trace(d).cell.is_none()))
    }

    /// Where a shot would go, and how many bubbles it would clear.
    pub fn aim(&self, degrees: f64) -> (Trace, usize) {
        if self.state.over() {
            return (Trace { path: vec![SHOOTER], cell: None }, 0);
        }
        let trace = self.trace(degrees);
        let clears = trace.cell.map_or(0, |cell| {
            let (popped, dropped) = self.state.board.clone().place(cell, self.state.hand[0]);
            popped.len() + dropped.len()
        });
        (trace, clears)
    }

    /// `None`, with nothing changed, if there's no room where it would land.
    pub fn shoot(&mut self, degrees: f64) -> Option<Outcome> {
        if self.solved() || self.state.over() {
            return None;
        }
        let Trace { path, cell } = self.trace(degrees);
        let cell = cell?;
        let mut next = self.state;
        let color = next.hand[0];
        let (popped, dropped) = next.board.place(cell, color);
        next.hand = [next.hand[1], 0];
        refill(&mut next, self.seed);
        next.misses += (popped.is_empty() && self.patience() > 0) as u8;
        let lowered = next.misses > 0 && next.misses == self.patience();
        if lowered {
            next.misses = 0;
            next.lowered += 1;
        }
        self.commit(next);
        Some(Outcome { color, path, cell, popped, dropped, lowered })
    }

    /// Trade the bubble to shoot for the next one. It undoes itself, so it
    /// isn't a move of its own.
    pub fn swap(&mut self) -> bool {
        let [a, b] = self.state.hand;
        self.state.hand = [b, a];
        a != b
    }

    fn commit(&mut self, next: State) {
        self.undo.push(std::mem::replace(&mut self.state, next));
        self.redo.clear();
    }

    /// Back to the board as it was dealt. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        let ceiling = |s: &State| (s.misses, s.lowered);
        let changed = self.state.board != self.start.board || ceiling(&self.state) != ceiling(&self.start);
        if changed {
            self.commit(self.start);
        }
        changed
    }

    pub fn undo(&mut self) -> bool {
        let Some(state) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.state, state));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(state) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.state, state));
        true
    }

    /// The shot that clears the most right now, or failing that, the one that
    /// joins the most of its color. It's the easiest aim that lands there.
    pub fn hint(&self) -> Option<Hint> {
        if self.solved() || self.state.over() {
            return None;
        }
        // The widest stretch of angles that reaches each cell.
        let mut reach: Vec<(usize, f64, f64)> = Vec::new();
        let mut last = None;
        for d in sweep() {
            let cell = self.trace(d).cell;
            match (cell, reach.last_mut()) {
                (Some(_), Some(r)) if cell == last => r.2 = d,
                (Some(c), _) => reach.push((c, d, d)),
                (None, _) => {}
            }
            last = cell;
        }
        reach.sort_by(|a, b| (b.2 - b.1).total_cmp(&(a.2 - a.1)));

        let mut best: Option<((usize, usize, usize), Hint)> = None;
        let mut seen = [false; CELLS];
        for (cell, from, to) in reach {
            if std::mem::replace(&mut seen[cell], true) {
                continue;
            }
            for (swap, color) in [(false, self.state.hand[0]), (true, self.state.hand[1])] {
                let mut board = self.state.board;
                board.0[cell] = color;
                let group = board.group(cell).len();
                board.0[cell] = 0;
                let (popped, dropped) = board.place(cell, color);
                let clears = popped.len() + dropped.len();
                // Then higher up, where it's less in the way.
                let worth = (clears, group, CELLS - cell / WIDTH);
                if best.is_none_or(|(w, _)| worth > w) {
                    // The middle one tried: between two, it might miss a gap.
                    let degrees = ((from + to) / 2.0 / SWEEP).round() * SWEEP;
                    best = Some((worth, Hint { degrees, swap, clears, group }));
                }
            }
        }
        best.map(|(_, hint)| hint)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level];
        out.extend(self.seed.to_le_bytes());
        write(&mut out, &self.start);
        write(&mut out, &self.state);
        for states in [&self.undo, &self.redo] {
            out.extend((states.len() as u32).to_le_bytes());
            states.iter().for_each(|s| write(&mut out, s));
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[version, level] = r.take(2)? else { return None };
        if version != SAVE_VERSION || level as usize >= LEVELS.len() {
            return None;
        }
        let seed = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
        let kind = &LEVELS[level as usize];
        let start = r.state(kind)?;
        let state = r.state(kind)?;
        let undo = r.states(kind)?;
        let redo = r.states(kind)?;
        r.0.is_empty().then_some(Game { level, seed, start, state, undo, redo })
    }
}

fn sweep() -> impl Iterator<Item = f64> {
    let steps = (LIMIT / SWEEP) as i32;
    (-steps..=steps).map(|k| k as f64 * SWEEP)
}

/// Deal into the empty places, and replace colors that have left the board.
fn refill(state: &mut State, seed: u64) {
    for i in 0..2 {
        if state.board.is_empty() {
            state.hand[i] = 0;
        } else if !state.board.has(state.hand[i]) || state.hand[i] == 0 {
            // Shuffle every color, then take the first still in play. What's
            // dealt then changes only if its color has gone.
            let mut rng = Rng::new(seed ^ (state.dealt as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let mut order: Vec<u8> = (1..=LEVELS.iter().map(|l| l.colors).max().unwrap_or(0)).collect();
            for k in (1..order.len()).rev() {
                order.swap(k, rng.below(k + 1));
            }
            state.hand[i] = order.into_iter().find(|&k| state.board.has(k)).unwrap_or(0);
            state.dealt += 1;
        }
    }
}

fn write(out: &mut Vec<u8>, s: &State) {
    out.extend(s.board.0);
    out.extend(s.hand);
    out.extend(s.dealt.to_le_bytes());
    out.extend([s.misses, s.lowered]);
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn state(&mut self, &Level { colors, patience, .. }: &Level) -> Option<State> {
        let board = Board(self.take(CELLS)?.try_into().ok()?);
        let hand: [u8; 2] = self.take(2)?.try_into().ok()?;
        let dealt = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        let &[misses, lowered] = self.take(2)? else { return None };
        // The ceiling stops once a bubble is one row past the last.
        let fits = board.depth() + lowered as usize <= ROWS + 1;
        let ceiling = if patience == 0 { misses == 0 && lowered == 0 } else { misses < patience && fits };
        let sound = ceiling
            && (0..CELLS).all(|c| board.0[c] <= colors && (board.0[c] == 0 || exists(c)))
            && board.loose().is_empty()
            && hand.iter().all(|&k| if board.is_empty() { k == 0 } else { k != 0 && board.has(k) });
        sound.then_some(State { board, hand, dealt, misses, lowered })
    }
    fn states(&mut self, level: &Level) -> Option<Vec<State>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.state(level)).collect()
    }
}
