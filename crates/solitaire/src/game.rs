//! Playable game state: unlimited undo and redo, hints, and a way back to
//! where the game could still be won. Nothing here keeps score.

use crate::table::{shuffled, Card, Kind, Move, Table};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// How many positions the solver looks at before giving up: on a fresh deal,
/// where another is easy to come by, and on one the player is in the middle of.
const DEAL_LIMIT: usize = 20_000;
const HINT_LIMIT: usize = 60_000;
/// The same for Golf, TriPeaks, and Pyramid, where each position takes far less work.
const SPREAD_HINT_LIMIT: usize = 400_000;

#[derive(Clone, Debug)]
pub struct Game {
    deck: Vec<Card>,
    table: Table,
    /// Every move so far, each with the table as it was before it.
    undo: Vec<(Table, Move)>,
    redo: Vec<Move>,
    /// The latest point we know can be won, as a number of moves made, and
    /// the moves that win from there. The deal itself always can be.
    known: usize,
    plan: Vec<Move>,
}

impl Game {
    /// Deal until the solver can win one.
    pub fn new(kind: Kind, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        loop {
            let deck = shuffled(kind, &mut rng);
            let table = Table::deal(kind, &deck);
            if let Some(plan) = table.solve(DEAL_LIMIT) {
                return Game { deck, table, undo: Vec::new(), redo: Vec::new(), known: 0, plan };
            }
        }
    }

    pub fn table(&self) -> &Table {
        &self.table
    }
    pub fn kind(&self) -> Kind {
        self.table.kind()
    }
    pub fn won(&self) -> bool {
        self.table.won()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn step(&mut self, m: Move) -> bool {
        let before = self.table;
        if self.won() || !self.table.play(m) {
            return false;
        }
        // The same cards can be paired either way round, so compare where the move leads.
        let planned = |p: &Move| {
            let mut t = before;
            t.play(*p) && t == self.table
        };
        if self.known == self.undo.len() && self.plan.first().is_some_and(planned) {
            self.plan.remove(0);
            self.known += 1;
        }
        self.undo.push((before, m));
        true
    }

    pub fn play(&mut self, m: Move) -> bool {
        let ok = self.step(m);
        if ok {
            self.redo.clear();
        }
        ok
    }

    pub fn undo(&mut self) -> bool {
        let Some((table, m)) = self.undo.pop() else { return false };
        self.table = table;
        self.redo.push(m);
        if self.known > self.undo.len() {
            self.known -= 1;
            self.plan.insert(0, m);
        }
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(m) = self.redo.pop() else { return false };
        self.step(m)
    }

    /// Back to the deal. Redo plays it all again.
    pub fn restart(&mut self) -> bool {
        self.rewind_to(0)
    }

    fn rewind_to(&mut self, moves: usize) -> bool {
        let any = self.undo.len() > moves;
        while self.undo.len() > moves {
            self.undo();
        }
        any
    }

    /// The next move of a way to win, or `None` if we can't find one from here.
    pub fn hint(&mut self) -> Option<Move> {
        if self.known < self.undo.len() {
            let limit = if self.kind().spread() { SPREAD_HINT_LIMIT } else { HINT_LIMIT };
            self.plan = self.table.solve(limit)?;
            self.known = self.undo.len();
        }
        self.plan.first().copied()
    }

    /// Go back to the latest point we can find a win from. Once a game can't
    /// be won it stays that way, so halving the gap finds the turning point.
    pub fn rewind(&mut self) -> bool {
        let mut lost = self.undo.len();
        while self.known + 1 < lost {
            let mid = (self.known + lost) / 2;
            match self.undo[mid].0.solve(DEAL_LIMIT) {
                Some(plan) => (self.known, self.plan) = (mid, plan),
                None => lost = mid,
            }
        }
        self.rewind_to(self.known)
    }

    /// Whether to offer to finish: every card in the columns is face up, and
    /// putting cards up, drawing as needed, is all that's left.
    pub fn finishable(&self) -> bool {
        !self.table.hidden() && self.table.finishing_move().is_some()
    }

    /// Play the next move of that.
    pub fn finish_step(&mut self) -> bool {
        self.table.finishing_move().is_some_and(|m| self.play(m))
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.table.kind() as u8];
        out.extend(&self.deck);
        out.extend((self.known as u32).to_le_bytes());
        let done: Vec<Move> = self.undo.iter().map(|&(_, m)| m).collect();
        for moves in [&done, &self.redo, &self.plan] {
            out.extend((moves.len() as u32).to_le_bytes());
            out.extend(moves.iter().flat_map(|m| [m.from, m.to, m.count]));
        }
        out
    }

    /// Restore from `save` output by playing it through. `None` if the data
    /// is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        if r.take(1)? != [SAVE_VERSION] {
            return None;
        }
        let kind = Kind::from_u8(r.take(1)?[0])?;
        let deck = r.take(kind.cards())?.to_vec();
        let mut sorted = deck.clone();
        sorted.sort_unstable();
        if !sorted.iter().enumerate().all(|(i, &c)| i == c as usize) {
            return None;
        }
        let known = r.number()?;
        let (done, redo, plan) = (r.moves()?, r.moves()?, r.moves()?);
        if !r.0.is_empty() || known > done.len() {
            return None;
        }

        let mut table = Table::deal(kind, &deck);
        let mut undo = Vec::with_capacity(done.len());
        for m in done {
            undo.push((table, m));
            if !table.play(m) {
                return None;
            }
        }
        replay(table, redo.iter().rev())?;
        let anchor = undo.get(known).map_or(table, |&(t, _)| t);
        if !replay(anchor, plan.iter())?.won() {
            return None;
        }
        Some(Game { deck, table, undo, redo, known, plan })
    }
}

/// The table after these moves, if they're all legal.
fn replay<'a>(mut table: Table, mut moves: impl Iterator<Item = &'a Move>) -> Option<Table> {
    moves.all(|&m| table.play(m)).then_some(table)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn number(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }
    fn moves(&mut self) -> Option<Vec<Move>> {
        let n = self.number()?;
        let bytes = self.take(n.checked_mul(3)?)?;
        Some(bytes.chunks(3).map(|b| Move { from: b[0], to: b[1], count: b[2] }).collect())
    }
}
