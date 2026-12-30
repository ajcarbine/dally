//! Playable game state: unlimited undo and redo, hints, and a way back to where the goal could still
//! be reached. The points belong to the board, so undo takes them back too, and nothing keeps them.

use crate::board::{Board, Setup, Spot, Step, Swap};
use crate::deal::{deal, deal_endless, Level};
use crate::solver::solve;
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// How many swaps a hint tries out before it gives up.
pub const LIMIT: usize = 4_000;
/// How many of the best swaps a hint tries before it takes any that works.
const TRIES: usize = 4;

#[derive(Clone, Debug)]
pub struct Game {
    level: Level,
    goal: u32,
    setup: Setup,
    board: Board,
    /// Each swap, and the board it was made on.
    undo: Vec<(Board, Swap)>,
    redo: Vec<Swap>,
    /// The latest point we know the goal can be reached from, as a number of swaps made, and the
    /// swaps that do it from there.
    known: usize,
    plan: Vec<Swap>,
}

impl Game {
    pub fn new(level: Level, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        loop {
            let (board, setup, goal) = deal(level, &mut rng);
            // It was reached before, so this seldom takes long.
            if let Some(plan) = solve(&board, &setup, goal, LIMIT) {
                return Game { level, goal, setup, board, undo: Vec::new(), redo: Vec::new(), known: 0, plan };
            }
        }
    }

    /// No goal, and no end to the tiles.
    pub fn endless(level: Level, seed: u64) -> Self {
        let (board, setup) = deal_endless(level, seed);
        Game { level, goal: 0, setup, board, undo: Vec::new(), redo: Vec::new(), known: 0, plan: Vec::new() }
    }

    pub fn is_endless(&self) -> bool {
        self.setup.endless.is_some()
    }
    pub fn level(&self) -> Level {
        self.level
    }
    /// The points that finish it. 0 if it's endless.
    pub fn goal(&self) -> u32 {
        self.goal
    }
    pub fn board(&self) -> &Board {
        &self.board
    }
    pub fn setup(&self) -> &Setup {
        &self.setup
    }
    /// How many tiles are still to drop in.
    pub fn waiting(&self) -> usize {
        self.board.waiting(&self.setup)
    }
    pub fn won(&self) -> bool {
        !self.is_endless() && self.board.points() >= self.goal
    }
    /// It's short of the goal, and no swap does anything. That's how an endless game ends.
    pub fn lost(&self) -> bool {
        !self.won() && self.board.swaps().next().is_none()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// What a swap would do, step by step. Nothing if it isn't allowed.
    pub fn chain(&self, a: Spot, b: Spot) -> Vec<Step> {
        Swap::between(a, b).filter(|_| !self.won()).map_or(Vec::new(), |swap| self.board.chain(swap, &self.setup))
    }

    fn step(&mut self, swap: Swap) -> bool {
        if self.won() {
            return false;
        }
        let Some(after) = self.board.after(swap, &self.setup) else { return false };
        if self.known == self.undo.len() && self.plan.first() == Some(&swap) {
            self.plan.remove(0);
            self.known += 1;
        }
        self.undo.push((self.board, swap));
        self.board = after;
        true
    }

    /// Trade two neighbors, if that does something.
    pub fn swap(&mut self, a: Spot, b: Spot) -> bool {
        let ok = Swap::between(a, b).is_some_and(|swap| self.step(swap));
        if ok {
            self.redo.clear();
        }
        ok
    }

    pub fn undo(&mut self) -> bool {
        let Some((board, swap)) = self.undo.pop() else { return false };
        self.board = board;
        self.redo.push(swap);
        if self.known > self.undo.len() {
            self.known -= 1;
            self.plan.insert(0, swap);
        }
        true
    }

    pub fn redo(&mut self) -> bool {
        self.redo.pop().is_some_and(|swap| self.step(swap))
    }

    /// Back to the deal. Redo plays it all again.
    pub fn restart(&mut self) -> bool {
        self.rewind_to(0)
    }

    fn rewind_to(&mut self, swaps: usize) -> bool {
        let any = self.undo.len() > swaps;
        while self.undo.len() > swaps {
            self.undo();
        }
        any
    }

    /// The best swap that leaves the goal in reach, or `None` if we can't find one from here.
    ///
    /// It goes by what the player can see. What's waiting above decides how long a chain reaction
    /// lasts, and a hint that picked the luckiest would only give that away. With no goal, any will do.
    pub fn hint(&mut self) -> Option<Swap> {
        if self.won() {
            return None;
        }
        if self.is_endless() {
            return self.board.swaps().max_by_key(|&swap| self.board.value(swap, &self.setup));
        }
        let mut swaps: Vec<(u32, Swap, Board)> =
            self.board.moves(&self.setup).map(|(swap, after)| (self.board.value(swap, &self.setup), swap, after)).collect();
        swaps.sort_by_key(|&(value, ..)| std::cmp::Reverse(value));
        for (_, swap, after) in swaps.into_iter().take(TRIES) {
            if let Some(mut plan) = solve(&after, &self.setup, self.goal, LIMIT / TRIES) {
                plan.insert(0, swap);
                (self.known, self.plan) = (self.undo.len(), plan);
                return Some(swap);
            }
        }
        if self.known < self.undo.len() {
            self.plan = solve(&self.board, &self.setup, self.goal, LIMIT)?;
            self.known = self.undo.len();
        }
        self.plan.first().copied()
    }

    /// Go back to about the latest point the goal can be reached from. Once it can't be, it stays
    /// that way, so halving the gap finds the turning point.
    pub fn rewind(&mut self) -> bool {
        if self.is_endless() {
            return false; // there's no goal to have in reach
        }
        let mut lost = self.undo.len();
        while self.known + 1 < lost {
            let middle = (self.known + lost) / 2;
            match solve(&self.undo[middle].0, &self.setup, self.goal, LIMIT) {
                Some(plan) => (self.known, self.plan) = (middle, plan),
                None => lost = middle,
            }
        }
        self.rewind_to(self.known)
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level as u8, self.is_endless() as u8];
        if let Some(endless) = self.setup.endless {
            // It all follows from the seed.
            out.extend(endless.seed.to_le_bytes());
        } else {
            let start = self.undo.first().map_or(&self.board, |(board, _)| board);
            let (w, h) = self.level.size();
            out.extend(self.goal.to_le_bytes());
            out.extend((0..w * h).map(|i| start.color(Spot { x: (i / h) as u8, y: (i % h) as u8 })));
            out.extend(&self.setup.supply);
        }
        out.extend((self.known as u32).to_le_bytes());
        let done: Vec<Swap> = self.undo.iter().map(|&(_, swap)| swap).collect();
        for swaps in [&done, &self.redo, &self.plan] {
            out.extend((swaps.len() as u32).to_le_bytes());
            out.extend(swaps.iter().map(|&swap| pack(swap)));
        }
        out
    }

    /// Restore from `save` output by playing it through. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        if r.byte()? != SAVE_VERSION {
            return None;
        }
        let level = Level::from_u8(r.byte()?)?;
        let mut game = match r.byte()? {
            0 => {
                let goal = r.number()?;
                let (board, setup) = level.lay_out(r.take(level.tiles())?)?;
                (goal > 0).then_some(Game { level, goal, setup, board, undo: Vec::new(), redo: Vec::new(), known: 0, plan: Vec::new() })?
            }
            1 => Game::endless(level, u64::from_le_bytes(r.take(8)?.try_into().ok()?)),
            _ => return None,
        };
        let known = r.number()? as usize;
        let (done, redo, plan) = (r.swaps()?, r.swaps()?, r.swaps()?);
        if !r.0.is_empty() || known > done.len() || game.is_endless() && (known > 0 || !plan.is_empty()) {
            return None;
        }

        // Only a goal needs a way to it. An endless game can be long, so it isn't copied more than it has to be.
        let mut anchor = game.clone();
        for (i, &swap) in done.iter().enumerate() {
            if !game.step(swap) {
                return None;
            }
            if i + 1 == known {
                anchor = game.clone();
            }
        }
        let mut ahead = game.clone();
        let reached = game.is_endless() || plan.iter().all(|&s| anchor.step(s)) && anchor.won();
        let sound = reached && redo.iter().rev().all(|&s| ahead.step(s));
        sound.then_some(Game { redo, known, plan, ..game })
    }
}

fn pack(Swap { at, up }: Swap) -> u8 {
    at.x | at.y << 3 | (up as u8) << 7
}

fn unpack(n: u8) -> Swap {
    Swap { at: Spot { x: n & 7, y: n >> 3 & 15 }, up: n >> 7 == 1 }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn swaps(&mut self) -> Option<Vec<Swap>> {
        let n = self.number()? as usize;
        Some(self.take(n)?.iter().map(|&b| unpack(b)).collect())
    }
}
