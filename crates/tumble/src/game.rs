//! Playable game state: unlimited undo and redo, and hints. The points belong to the board, so undo
//! takes them back too, and nothing keeps them.

use crate::board::{Board, Setup, Spot, Step, Swap};
use crate::deal::{deal, Level};

const SAVE_VERSION: u8 = 2;
/// Its endless games can still be opened. Its others only had so many tiles.
const OLD_VERSION: u8 = 1;

#[derive(Clone, Debug)]
pub struct Game {
    level: Level,
    /// 0 if it's endless.
    goal: u32,
    setup: Setup,
    board: Board,
    /// Each swap, and the board it was made on.
    undo: Vec<(Board, Swap)>,
    redo: Vec<Swap>,
}

impl Game {
    pub fn new(level: Level, seed: u64) -> Self {
        Self::start(level, level.goal(), seed)
    }

    /// No goal.
    pub fn endless(level: Level, seed: u64) -> Self {
        Self::start(level, 0, seed)
    }

    fn start(level: Level, goal: u32, seed: u64) -> Self {
        let (board, setup) = deal(level, seed);
        Game { level, goal, setup, board, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn is_endless(&self) -> bool {
        self.goal == 0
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
    pub fn won(&self) -> bool {
        !self.is_endless() && self.board.points() >= self.goal
    }
    /// It isn't won, and no swap does anything. That's how an endless game ends.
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
        true
    }

    pub fn redo(&mut self) -> bool {
        self.redo.pop().is_some_and(|swap| self.step(swap))
    }

    /// Back to the deal. Redo plays it all again.
    pub fn restart(&mut self) -> bool {
        let any = self.can_undo();
        while self.undo() {}
        any
    }

    /// The best swap, or `None` if it's over.
    ///
    /// It goes by what the player can see. What drops in decides how long a chain reaction lasts, and a
    /// hint that picked the luckiest would only give that away.
    pub fn hint(&self) -> Option<Swap> {
        let swaps = self.board.swaps().filter(|_| !self.won());
        swaps.max_by_key(|&swap| self.board.value(swap, &self.setup))
    }

    /// Compact binary snapshot, undo history included. The board and its tiles follow from the seed.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level as u8];
        out.extend(self.goal.to_le_bytes());
        out.extend(self.setup.seed.to_le_bytes());
        out.extend((self.undo.len() as u32).to_le_bytes());
        out.extend(self.undo.iter().map(|&(_, swap)| pack(swap)));
        out.extend((self.redo.len() as u32).to_le_bytes());
        out.extend(self.redo.iter().map(|&swap| pack(swap)));
        out
    }

    /// Restore from `save` output by playing it through. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let version = r.byte()?;
        let level = Level::from_u8(r.byte()?)?;
        let old = version == OLD_VERSION && r.byte()? == 1;
        if version != SAVE_VERSION && !old {
            return None;
        }
        let goal = if old { 0 } else { r.number()? };
        let mut game = Game::start(level, goal, u64::from_le_bytes(r.take(8)?.try_into().ok()?));
        // The old ones also had a way to the goal, which was empty if there wasn't one.
        let none = |r: &mut Reader| !old || r.number() == Some(0);
        let sound = none(&mut r);
        let (done, redo) = (r.swaps()?, r.swaps()?);
        if !sound || !none(&mut r) || !r.0.is_empty() || !done.into_iter().all(|swap| game.step(swap)) {
            return None;
        }
        let mut ahead = game.clone();
        redo.iter().rev().all(|&swap| ahead.step(swap)).then_some(Game { redo, ..game })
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
