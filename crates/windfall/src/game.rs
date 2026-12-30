//! Playable game state: shooting, swapping, power-ups, points, the ceiling,
//! unlimited undo and redo, and hints. Points are only for the board in play.

use crate::board::{exists, neighbors, Board, Cleared, Power, Trace, CELLS, LIMIT, ROWS, SHOOTER, WIDTH};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 4;
/// The version before had room for fewer rows, and counted only the shots that
/// popped nothing.
const OLD_VERSION: u8 = 3;
const OLD_CELLS: usize = 19 * WIDTH;
/// The most power-ups a board can hold.
const MOST: usize = 5;

/// How a level's boards are dealt.
struct Level {
    /// Rows in view at the start.
    rows: usize,
    /// Rows above those, out of sight.
    hidden: usize,
    /// Hidden rows come down whenever fewer than this many are in view.
    keep: usize,
    colors: u8,
    /// How often, in percent, a bubble copies one beside it.
    clumps: usize,
    /// Everything comes down a row after this many shots, whatever they do. 0 if
    /// it never does.
    pace: u8,
    /// How wide a bubble is while it moves. The smaller it is, the less exact
    /// the aim through a gap has to be.
    size: f64,
    /// How many bubbles hold a power-up.
    powers: usize,
}

/// Added to the level in a save, if it's endless.
const ENDLESS: u8 = 3;
/// How many shots an endless game can take back. Each is a whole board to save.
const ENDLESS_UNDO: usize = 500;

const LEVELS: [Level; 3] = [
    Level { rows: 5, hidden: 3, keep: 4, colors: 4, clumps: 20, pace: 0, size: 0.7, powers: 3 },
    Level { rows: 7, hidden: 7, keep: 5, colors: 5, clumps: 25, pace: 4, size: 0.75, powers: 4 },
    Level { rows: 8, hidden: 10, keep: 7, colors: 6, clumps: 45, pace: 3, size: 0.8, powers: 5 },
];

/// Degrees between the shots a hint considers.
const SWEEP: f64 = 0.25;
/// The same, when a new board is played through to check it. Fewer is faster.
const ROUGH_SWEEP: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    board: Board,
    /// Bubbles that hold a power-up: the cell, and which it is. Then it's 0 once
    /// the bubble is gone.
    held: [(u8, u8); MOST],
    /// Power-ups that were freed and not yet shot, oldest first. 0 is none.
    stash: [u8; MOST],
    /// One of those, if it's to be shot before what's in hand. 0 is none.
    loaded: u8,
    /// The next two colors. 0 once the board is clear.
    hand: [u8; 2],
    /// How many bubbles have been dealt. It picks the next one, so undoing and
    /// shooting again deals the same.
    dealt: u32,
    /// Shots since they last brought everything down.
    since: u8,
    points: u32,
    /// Rows put in above the first ones, in an endless game. Every cell's number is higher by that
    /// many rows than it was at the start.
    added: u32,
}

impl State {
    /// A bubble has come down past the last row.
    fn over(&self) -> bool {
        self.board.depth() > ROWS
    }

    /// Bring everything down a row. An endless game always has more of them out of sight.
    fn lower(&mut self, endless: Option<(&Level, u64)>) {
        self.board.down += 1;
        if let Some((level, seed)) = endless.filter(|_| self.board.hidden() < 2) {
            self.add_rows(level, seed);
        }
    }

    /// Put two more rows in at the top, out of sight. It takes two, since every other row is shifted.
    fn add_rows(&mut self, level: &Level, seed: u64) {
        const NEW: usize = 2 * WIDTH;
        self.added += 2;
        self.board.down -= 2;
        self.board.cells.copy_within(..CELLS - NEW, NEW);
        self.board.cells[..NEW].fill(0);
        for (cell, power) in &mut self.held {
            *cell = if *power == 0 { 0 } else { *cell + NEW as u8 };
        }
        let mut rng = Rng::new(seed ^ (self.added as u64).wrapping_mul(0xD1B5_4A32_D192_ED03));
        // From the bottom up, so that clumps go on from the row below.
        let cells: Vec<usize> = (0..NEW).rev().filter(|&c| exists(c)).collect();
        cells.iter().for_each(|&cell| paint(&mut self.board, cell, level, &mut rng));

        // Power-ups are about as common as on a board that ends, as long as there's room to keep them.
        let kept = self.stash.iter().filter(|&&w| w != 0).count() + self.held.iter().filter(|h| h.1 != 0).count();
        let wanted = rng.below(level.rows + level.hidden) < 2 * level.powers;
        if let Some(place) = self.held.iter_mut().find(|h| h.1 == 0).filter(|_| wanted && kept < MOST) {
            *place = (cells[rng.below(cells.len())] as u8, Power::ALL[rng.below(Power::ALL.len())].bubble());
        }
    }

    /// Take the power-ups out of these cells.
    fn free(&mut self, cells: impl Iterator<Item = usize>) -> Vec<(usize, u8)> {
        let mut freed = Vec::new();
        for cell in cells {
            for (at, power) in self.held.iter_mut().filter(|(at, power)| *at as usize == cell && *power != 0) {
                freed.push((*at as usize, std::mem::take(power)));
            }
        }
        let mut places = self.stash.iter_mut().filter(|w| **w == 0);
        for (&(_, power), place) in freed.iter().zip(&mut places) {
            *place = power;
        }
        freed
    }

    /// The bubble that goes next.
    fn next(&self) -> u8 {
        if self.loaded != 0 { self.loaded } else { self.hand[0] }
    }

    /// Take it, and move up what's behind it.
    fn take_next(&mut self) -> u8 {
        let next = self.next();
        if self.loaded != 0 {
            if let Some(at) = self.stash.iter().position(|&w| w == next) {
                self.stash[at..].rotate_left(1);
                self.stash[MOST - 1] = 0;
            }
            self.loaded = 0;
        } else {
            self.hand = [self.hand[1], 0];
        }
        next
    }
}

/// Give a cell a color, often from one beside it.
fn paint(board: &mut Board, cell: usize, level: &Level, rng: &mut Rng) {
    let beside: Vec<u8> = neighbors(cell).map(|c| board.cells[c]).filter(|&k| k != 0).collect();
    board.cells[cell] = if !beside.is_empty() && rng.below(100) < level.clumps {
        beside[rng.below(beside.len())]
    } else {
        1 + rng.below(level.colors as usize) as u8
    };
}

/// What a shot did.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub color: u8,
    pub path: Vec<(f64, f64)>,
    pub cell: usize,
    pub cleared: Cleared,
    /// The power-ups it freed: the cell each was in, and the bubble it now is.
    pub freed: Vec<(usize, u8)>,
    pub points: u32,
    /// Rows that everything came down after it.
    pub rows: u8,
}

/// Each popped bubble is worth more in a bigger group, and each one that falls
/// is worth more still.
fn worth(cleared: &Cleared) -> u32 {
    let (popped, dropped) = (cleared.popped.len() as u32, cleared.dropped.len() as u32);
    10 * (popped * popped.saturating_sub(2).max(1) + dropped * (dropped + 1))
}

/// A good shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    pub degrees: f64,
    /// It's for the second color in hand, so swap first.
    pub swap: bool,
    /// The power-up it's for, to be loaded first. 0 for a color.
    pub power: u8,
    /// How many bubbles it clears, the one shot included.
    pub clears: usize,
    /// How many of its color it would join, itself included. 0 for a power-up.
    pub group: usize,
}

#[derive(Clone, Debug)]
pub struct Game {
    level: u8,
    endless: bool,
    seed: u64,
    start: State,
    state: State,
    undo: Vec<State>,
    redo: Vec<State>,
}

impl Game {
    /// `level` is 0 to 2, easiest first. Where rows keep coming, a few deals
    /// can't be won however they're played, so those are dealt again.
    pub fn new(level: u8, seed: u64) -> Self {
        let level = level.min(LEVELS.len() as u8 - 1);
        let mut rng = Rng::new(seed);
        loop {
            let game = Self::deal(level, seed, &mut rng);
            if LEVELS[level as usize].pace == 0 || game.clone().play_out() {
                return game;
            }
        }
    }

    /// Rows never stop coming, so it's never cleared.
    pub fn endless(level: u8, seed: u64) -> Self {
        let level = level.min(LEVELS.len() as u8 - 1);
        Game { endless: true, ..Self::deal(level, seed, &mut Rng::new(seed)) }
    }

    /// Whether following rough hints clears the board.
    fn play_out(&mut self) -> bool {
        while let Some(hint) = self.best(ROUGH_SWEEP) {
            self.follow(&hint);
            if self.shoot(hint.degrees).is_none() {
                break;
            }
        }
        self.solved()
    }

    fn deal(level: u8, seed: u64, rng: &mut Rng) -> Self {
        let kind = &LEVELS[level as usize];
        let &Level { rows, hidden, powers, .. } = kind;
        let mut board = Board { cells: [0; CELLS], down: -(hidden as i8) };
        let dealt: Vec<usize> = (0..(hidden + rows) * WIDTH).filter(|&c| exists(c)).collect();
        dealt.iter().for_each(|&cell| paint(&mut board, cell, kind, rng));
        // Spread out over all the rows, with one of each before any repeats.
        let mut held = [(0, 0); MOST];
        let share = dealt.len() / powers;
        let mut kinds = Vec::new();
        for (i, place) in held.iter_mut().take(powers).enumerate() {
            if kinds.is_empty() {
                kinds.extend(Power::ALL);
            }
            let power = kinds.swap_remove(rng.below(kinds.len()));
            *place = (dealt[i * share + rng.below(share)] as u8, power.bubble());
        }
        let mut start = State { board, held, stash: [0; MOST], loaded: 0, hand: [0; 2], dealt: 0, since: 0, points: 0, added: 0 };
        refill(&mut start, seed);
        Game { level, endless: false, seed, start, state: start, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn is_endless(&self) -> bool {
        self.endless
    }
    /// How many rows have been put in above the first ones, which only an endless game does. It adds
    /// that many to the row of every cell.
    pub fn added(&self) -> u32 {
        self.state.added
    }
    pub fn board(&self) -> &Board {
        &self.state.board
    }
    /// The next two colors.
    pub fn hand(&self) -> [u8; 2] {
        self.state.hand
    }
    /// Power-ups still in bubbles: the cell, and the bubble it will be. The player
    /// isn't told, and hints don't use it.
    pub fn held(&self) -> Vec<(usize, u8)> {
        self.state.held.iter().filter(|h| h.1 != 0).map(|&(cell, power)| (cell as usize, power)).collect()
    }
    /// Power-ups that were freed and not yet shot, oldest first.
    pub fn stash(&self) -> Vec<u8> {
        self.state.stash.into_iter().filter(|&w| w != 0).collect()
    }
    /// The one of those that goes before what's in hand, or 0.
    pub fn loaded(&self) -> u8 {
        self.state.loaded
    }
    /// For this board only.
    pub fn points(&self) -> u32 {
        self.state.points
    }
    /// Shots since they last brought everything down a row, and how many it
    /// takes. The second is 0 if they never do.
    pub fn pace(&self) -> (u8, u8) {
        (self.state.since, LEVELS[self.level as usize].pace)
    }
    /// How wide a bubble is while it moves.
    pub fn size(&self) -> f64 {
        LEVELS[self.level as usize].size
    }
    fn trace(&self, degrees: f64) -> Trace {
        self.state.board.trace(degrees, self.size())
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
        !self.solved() && (self.state.over() || sweep(SWEEP).all(|d| self.trace(d).cell.is_none()))
    }

    /// Where a shot would go, and how many bubbles it would clear.
    pub fn aim(&self, degrees: f64) -> (Trace, usize) {
        if self.state.over() {
            return (Trace { path: vec![SHOOTER], cell: None, hit: None }, 0);
        }
        let trace = self.trace(degrees);
        let clears = trace.cell.map_or(0, |cell| {
            let mut board = self.state.board;
            board.land(cell, trace.hit, self.state.next()).len()
        });
        (trace, clears)
    }

    /// `None`, with nothing changed, if there's no room where it would land.
    pub fn shoot(&mut self, degrees: f64) -> Option<Outcome> {
        if self.solved() || self.state.over() {
            return None;
        }
        let Trace { path, cell, hit } = self.trace(degrees);
        let cell = cell?;
        let mut next = self.state;
        let color = next.take_next();
        let cleared = next.board.land(cell, hit, color);
        let points = worth(&cleared);
        next.points = next.points.saturating_add(points);
        let freed = next.free(cleared.popped.iter().chain(&cleared.dropped).copied());

        let kind = &LEVELS[self.level as usize];
        let &Level { keep, pace, .. } = kind;
        let endless = self.endless.then_some((kind, self.seed));
        let mut rows = 0;
        if pace > 0 {
            next.since += 1;
            if next.since == pace {
                next.since = 0;
                next.lower(endless);
                rows += 1;
            }
        }
        while next.board.hidden() > 0 && next.board.depth() < keep {
            next.lower(endless);
            rows += 1;
        }

        refill(&mut next, self.seed);
        self.commit(next);
        Some(Outcome { color, path, cell, cleared, freed, points, rows })
    }

    /// Load a power-up from the stash, in place of any other. Swapping puts it
    /// back, so it isn't a move of its own.
    pub fn load_power(&mut self, power: u8) -> bool {
        let have = power != 0 && self.state.stash.contains(&power);
        if have {
            self.state.loaded = power;
        }
        have
    }

    /// Get ready to take a hint.
    pub fn follow(&mut self, hint: &Hint) {
        self.state.loaded = 0;
        if hint.swap {
            self.swap();
        }
        self.load_power(hint.power);
    }

    /// Trade the two colors, or put back the power-up that's loaded. It undoes
    /// itself, so it isn't a move of its own.
    pub fn swap(&mut self) -> bool {
        if std::mem::take(&mut self.state.loaded) != 0 {
            return true;
        }
        let [a, b] = self.state.hand;
        self.state.hand = [b, a];
        a != b
    }

    fn commit(&mut self, next: State) {
        self.undo.push(std::mem::replace(&mut self.state, next));
        self.redo.clear();
        if self.endless && self.undo.len() > ENDLESS_UNDO {
            self.undo.remove(0);
        }
    }

    /// Back to the board as it was dealt. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        let changed = self.state.board != self.start.board || self.state.since != self.start.since;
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
    /// joins the most of its color. It's the easiest aim that lands there. It
    /// leaves out the second color while a power-up is loaded, since that one is
    /// then two away.
    pub fn hint(&self) -> Option<Hint> {
        self.best(SWEEP)
    }

    /// The best of the shots this many degrees apart.
    fn best(&self, step: f64) -> Option<Hint> {
        if self.solved() || self.state.over() {
            return None;
        }
        let shots: Vec<(f64, Trace)> = sweep(step).map(|d| (d, self.trace(d))).collect();
        let mut best: Option<((usize, usize, usize), Hint)> = None;
        let [first, second] = self.state.hand;
        let mut choices = vec![(false, first)];
        if self.state.loaded == 0 {
            choices.push((true, second));
        }
        choices.extend(Power::ALL.map(|p| (false, p.bubble())).into_iter().filter(|c| self.state.stash.contains(&c.1)));
        for (swap, bubble) in choices {
            // What a color does depends only on where it lands. For a power-up,
            // what it hits matters too.
            let power = Power::from_bubble(bubble).is_some();
            // The widest stretch of angles that does each thing.
            let mut reach: Vec<((usize, Option<usize>), f64, f64)> = Vec::new();
            let mut last = None;
            for (d, trace) in &shots {
                let lands = trace.cell.map(|cell| (cell, trace.hit.filter(|_| power)));
                match (lands, reach.last_mut()) {
                    (Some(_), Some(r)) if lands == last => r.2 = *d,
                    (Some(l), _) => reach.push((l, *d, *d)),
                    (None, _) => {}
                }
                last = lands;
            }
            reach.sort_by(|a, b| (b.2 - b.1).total_cmp(&(a.2 - a.1)));

            let mut seen = Vec::new();
            for (lands, from, to) in reach {
                if seen.contains(&lands) {
                    continue;
                }
                seen.push(lands);
                let (cell, hit) = lands;
                let mut board = self.state.board;
                let group = if power {
                    0
                } else {
                    board.cells[cell] = bubble;
                    board.group(cell).len()
                };
                board.cells[cell] = 0;
                let clears = board.land(cell, hit, bubble).len();
                // Then higher up, where it's less in the way.
                let worth = (clears, group, CELLS - cell / WIDTH);
                if best.is_none_or(|(w, _)| worth > w) {
                    // The middle one tried: between two, it might miss a gap.
                    let degrees = ((from + to) / 2.0 / step).round() * step;
                    best = Some((worth, Hint { degrees, swap, power: if power { bubble } else { 0 }, clears, group }));
                }
            }
        }
        best.map(|(_, hint)| hint)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level + if self.endless { ENDLESS } else { 0 }];
        out.extend(self.seed.to_le_bytes());
        let write = |out: &mut Vec<u8>, s: &State| {
            write(out, s);
            if self.endless {
                out.extend(s.added.to_le_bytes());
            }
        };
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
        let mut r = Reader { data, old: data.first() == Some(&OLD_VERSION), endless: false };
        let &[version, level] = r.take(2)? else { return None };
        r.endless = level >= ENDLESS && !r.old;
        let level = if r.endless { level - ENDLESS } else { level };
        if version != SAVE_VERSION && !r.old || level as usize >= LEVELS.len() {
            return None;
        }
        let seed = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
        let kind = &LEVELS[level as usize];
        let start = r.state(kind)?;
        let state = r.state(kind)?;
        let undo = r.states(kind)?;
        let redo = r.states(kind)?;
        r.data.is_empty().then_some(Game { level, endless: r.endless, seed, start, state, undo, redo })
    }
}

fn sweep(step: f64) -> impl Iterator<Item = f64> {
    let steps = (LIMIT / step) as i32;
    (-steps..=steps).map(move |k| k as f64 * step)
}

/// Deal into the empty places, and replace colors that are no longer in view.
fn refill(state: &mut State, seed: u64) {
    for i in 0..2 {
        let now = state.hand[i];
        if state.board.is_empty() {
            state.hand[i] = 0;
            state.stash = [0; MOST];
        } else if now == 0 || !state.board.has(now) {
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
    out.extend(s.board.cells);
    out.extend([s.board.down as u8, s.since]);
    s.held.iter().for_each(|&(cell, power)| out.extend([cell, power]));
    out.extend(s.stash);
    out.push(s.loaded);
    out.extend(s.hand);
    out.extend(s.dealt.to_le_bytes());
    out.extend(s.points.to_le_bytes());
}

struct Reader<'a> {
    data: &'a [u8],
    /// It's from `OLD_VERSION`.
    old: bool,
    endless: bool,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.data.split_at_checked(n)?;
        self.data = rest;
        Some(head)
    }
    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn state(&mut self, &Level { hidden, colors, pace, .. }: &Level) -> Option<State> {
        // The rows there's now room for go after the rest, empty.
        let mut cells = [0; CELLS];
        let saved = self.take(if self.old { OLD_CELLS } else { CELLS })?;
        cells[..saved.len()].copy_from_slice(saved);
        let &[down, since] = self.take(2)? else { return None };
        let since = if self.old { 0 } else { since };
        let board = Board { cells, down: down as i8 };
        let mut held = [(0, 0); MOST];
        for h in &mut held {
            let &[cell, power] = self.take(2)? else { return None };
            *h = (cell, power);
        }
        let stash: [u8; MOST] = self.take(MOST)?.try_into().ok()?;
        let loaded = self.take(1)?[0];
        let hand: [u8; 2] = self.take(2)?.try_into().ok()?;
        let (dealt, points) = (self.number()?, self.number()?);
        let added = if self.endless { self.number()? } else { 0 };

        // Everything stops once a bubble is one row past the last.
        let lowest = if self.endless { -2 } else if pace == 0 { 0 } else { ROWS as i8 };
        let reaches = -(hidden as i8)..=lowest;
        let place = reaches.contains(&board.down) && board.depth() <= ROWS + 1 && since < pace.max(1);
        let is_power = |k: u8| Power::from_bubble(k).is_some();
        let sound = place
            && added % 2 == 0
            && !(self.endless && board.depth() == 0)
            && (0..CELLS).all(|c| cells[c] <= colors && (cells[c] == 0 || exists(c)))
            && (0..board.hidden() * WIDTH).all(|c| cells[c] != 0 || !exists(c))
            && board.loose().is_empty()
            && held.iter().enumerate().all(|(i, &(cell, power))| {
                let taken = held[..i].iter().any(|h| h.0 == cell && h.1 != 0);
                power == 0 || is_power(power) && !taken && cells.get(cell as usize).is_some_and(|&k| k != 0)
            })
            && stash.iter().all(|&w| w == 0 || is_power(w))
            && stash.is_sorted_by_key(|&w| w == 0)
            && (loaded == 0 || stash.contains(&loaded))
            && hand.iter().all(|&k| if board.is_empty() { k == 0 } else { k != 0 && board.has(k) });
        sound.then_some(State { board, held, stash, loaded, hand, dealt, since, points, added })
    }
    fn states(&mut self, level: &Level) -> Option<Vec<State>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.state(level)).collect()
    }
}
