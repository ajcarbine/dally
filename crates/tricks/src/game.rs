//! A whole game, from the first deal to the final score, with unlimited undo
//! and redo. Everything that happens is kept as a list, so undo plays it again
//! from the start and stops sooner.

use crate::cards::*;
use crate::player::{Level, View, exchange};
use crate::round::{Kind, NO_BID, Round};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 2;
/// The person. The other three seats are the computer's.
pub const YOU: usize = 0;
/// How many seats to the left each hand's cards go: left, right, across, and
/// then kept.
const PASSES: [usize; 4] = [1, 3, 2, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    Pass,
    Bid,
    Play,
    /// The hand is over, and there's another to deal.
    Scored,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Play(Card),
    Bid(u8),
    Pass(Set),
    Deal,
}

/// The game as it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    seed: u64,
    pub target: i32,
    /// Counting from 0.
    pub hand: u32,
    pub phase: Phase,
    pub round: Round,
    /// What each seat has passed this hand. Empty until it does.
    pub gave: [Set; 4],
    /// Partners in Spades have the same score.
    pub scores: [i32; 4],
    /// Extra tricks in Spades, for each side, since the last penalty.
    pub bags: [u8; 2],
    /// What the last finished hand changed each score by.
    pub change: [i32; 4],
}

impl Table {
    fn new(kind: Kind, short: bool, seed: u64) -> Self {
        let target = match kind {
            Kind::Hearts => 100,
            Kind::Spades => 500,
        };
        let mut t = Table {
            seed,
            target: if short { target / 2 } else { target },
            hand: 0,
            phase: Phase::Play,
            round: Round::new(kind, [0; 4], 0),
            gave: [0; 4],
            scores: [0; 4],
            bags: [0; 2],
            change: [0; 4],
        };
        t.deal();
        t
    }

    fn deal(&mut self) {
        let mut rng = Rng::new(self.seed ^ u64::from(self.hand).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut deck: [Card; 52] = std::array::from_fn(|i| i as Card);
        for i in (1..52).rev() {
            deck.swap(i, rng.below(i + 1));
        }
        let hands: [Set; 4] = std::array::from_fn(|s| set(&deck[s * 13..][..13]));
        self.gave = [0; 4];
        self.change = [0; 4];
        match self.round.kind {
            Kind::Hearts => {
                self.round = exchange(hands, [0; 4], 0);
                self.phase = if self.pass_to() == 0 { Phase::Play } else { Phase::Pass };
            }
            Kind::Spades => {
                // The seat to the dealer's left bids first, and leads.
                self.round = Round::new(Kind::Spades, hands, (self.dealer() + 1) % 4);
                self.phase = Phase::Bid;
            }
        }
    }

    pub fn kind(&self) -> Kind {
        self.round.kind
    }

    /// How many seats to the left cards are passed this hand, or 0.
    pub fn pass_to(&self) -> usize {
        if self.kind() == Kind::Hearts { PASSES[self.hand as usize % 4] } else { 0 }
    }

    /// Who dealt this hand of Spades. You deal the first.
    pub fn dealer(&self) -> usize {
        self.hand as usize % 4
    }

    /// Whose turn it is. Between hands, it's yours to deal the next.
    pub fn turn(&self) -> Option<usize> {
        match self.phase {
            Phase::Pass => self.gave.iter().position(|&g| g == 0),
            Phase::Bid => (0..4).map(|i| self.round.trick.seat(i)).find(|&s| self.round.bids[s] == NO_BID),
            Phase::Play => Some(self.round.turn()),
            Phase::Scored => Some(YOU),
            Phase::Over => None,
        }
    }

    /// Do what's asked for whoever's turn it is, if the rules allow it.
    fn act(&mut self, act: Act) -> bool {
        let Some(seat) = self.turn() else { return false };
        match (self.phase, act) {
            (Phase::Pass, Act::Pass(cards)) => {
                if cards.count_ones() != 3 || cards & !self.round.hands[seat] != 0 {
                    return false;
                }
                self.gave[seat] = cards;
                if !self.gave.contains(&0) {
                    self.round = exchange(self.round.hands, self.gave, self.pass_to());
                    self.phase = Phase::Play;
                }
            }
            (Phase::Bid, Act::Bid(n)) => {
                if n > 13 {
                    return false;
                }
                self.round.bids[seat] = n;
                if !self.round.bids.contains(&NO_BID) {
                    self.phase = Phase::Play;
                }
            }
            (Phase::Play, Act::Play(c)) => {
                if c >= 52 || self.round.legal() & only(c) == 0 {
                    return false;
                }
                self.round.play(c);
                if self.round.done() {
                    self.score();
                }
            }
            (Phase::Scored, Act::Deal) => {
                self.hand += 1;
                self.deal();
            }
            _ => return false,
        }
        true
    }

    fn score(&mut self) {
        match self.kind() {
            Kind::Hearts => self.change = self.round.hearts_result(),
            Kind::Spades => {
                for side in 0..2 {
                    let (mut score, extra) = self.round.spades_result(side);
                    self.bags[side] += extra;
                    if self.bags[side] >= 10 {
                        self.bags[side] -= 10;
                        score -= 100;
                    }
                    self.change[side] = score;
                    self.change[side + 2] = score;
                }
            }
        }
        for s in 0..4 {
            self.scores[s] += self.change[s];
        }
        let reached = self.scores.iter().any(|&s| s >= self.target);
        // Partnerships that are level play another hand.
        let level = self.kind() == Kind::Spades && self.scores[0] == self.scores[1];
        self.phase = if reached && !level { Phase::Over } else { Phase::Scored };
    }

    /// Who won, once the game is over: as bits, since seats can share it.
    pub fn winners(&self) -> u8 {
        if self.phase != Phase::Over {
            return 0;
        }
        let best = match self.kind() {
            Kind::Hearts => self.scores.iter().min(),
            Kind::Spades => self.scores.iter().max(),
        };
        (0..4).filter(|&s| Some(&self.scores[s]) == best).fold(0, |w, s| w | 1 << s)
    }

    /// Everything `seat` can know.
    pub fn view(&self, seat: usize) -> View {
        let to = (seat + self.pass_to()) % 4;
        let gave = (self.phase != Phase::Pass && self.gave[seat] != 0).then_some((to, self.gave[seat]));
        View::new(seat, &self.round, gave, self.scores, self.target)
    }

    /// What a computer player of this level would do in the seat whose turn it is.
    fn advice(&self, level: Level) -> Option<Act> {
        let view = self.view(self.turn()?);
        match self.phase {
            Phase::Pass => Some(Act::Pass(view.pass(level, self.pass_to()))),
            Phase::Bid => Some(Act::Bid(view.bid(level))),
            Phase::Play => Some(Act::Play(view.card(level))),
            Phase::Scored | Phase::Over => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    kind: Kind,
    short: bool,
    seed: u64,
    /// How well each seat plays. Yours is there only to keep the count.
    levels: [Level; 4],
    table: Table,
    /// Everything done so far, by everyone, and whether it was you.
    done: Vec<(Act, bool)>,
    /// What undo took back, latest first.
    redo: Vec<(Act, bool)>,
}

impl Game {
    pub fn new(kind: Kind, short: bool, seed: u64) -> Self {
        Game { kind, short, seed, levels: [Level::Hard; 4], table: Table::new(kind, short, seed), done: Vec::new(), redo: Vec::new() }
    }

    pub fn table(&self) -> &Table {
        &self.table
    }
    pub fn short(&self) -> bool {
        self.short
    }
    pub fn level(&self, seat: usize) -> Level {
        self.levels[seat]
    }
    /// From the player's next move. What's been done stays as it is, and so
    /// does what redo would bring back.
    pub fn set_level(&mut self, seat: usize, level: Level) {
        if seat != YOU {
            self.levels[seat] = level;
        }
    }
    pub fn can_undo(&self) -> bool {
        self.done.iter().any(|&(_, you)| you)
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn apply(&mut self, act: Act) -> bool {
        let you = self.table.turn() == Some(YOU);
        let ok = self.table.act(act);
        if ok {
            self.done.push((act, you));
        }
        ok
    }

    /// Your move.
    pub fn act(&mut self, act: Act) -> bool {
        let ok = self.table.turn() == Some(YOU) && self.apply(act);
        if ok {
            self.redo.clear();
        }
        ok
    }

    /// One computer player's move. False if it's your turn, or the game is over.
    pub fn step(&mut self) -> bool {
        let Some(seat) = self.table.turn().filter(|&s| s != YOU) else { return false };
        self.table.advice(self.levels[seat]).is_some_and(|act| self.apply(act))
    }

    /// Take back your last move, and everything since.
    pub fn undo(&mut self) -> bool {
        let Some(at) = self.done.iter().rposition(|&(_, you)| you) else { return false };
        self.back_to(at);
        true
    }

    /// Back to your first decision. Redo plays it all again.
    pub fn restart(&mut self) -> bool {
        let Some(at) = self.done.iter().position(|&(_, you)| you) else { return false };
        self.back_to(at);
        true
    }

    fn back_to(&mut self, at: usize) {
        self.redo.extend(self.done.drain(at..).rev());
        self.table = Table::new(self.kind, self.short, self.seed);
        for &(act, _) in &self.done {
            self.table.act(act);
        }
    }

    /// Your next move again, and what the computer players did after it.
    pub fn redo(&mut self) -> bool {
        let Some((act, _)) = self.redo.pop() else { return false };
        self.apply(act);
        while let Some((act, _)) = self.redo.pop_if(|&mut (_, you)| !you) {
            self.apply(act);
        }
        true
    }

    /// What the best computer player would do in your place, knowing what you
    /// know.
    pub fn hint(&self) -> Option<Act> {
        if self.table.turn() == Some(YOU) { self.table.advice(Level::Hard) } else { None }
    }

    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.kind as u8, self.short as u8];
        out.extend(self.levels[1..].iter().map(|&l| l as u8));
        out.extend(self.seed.to_le_bytes());
        out.extend((self.done.len() as u32).to_le_bytes());
        for &(act, _) in self.done.iter().chain(self.redo.iter().rev()) {
            match act {
                Act::Play(c) => out.push(c),
                Act::Bid(n) => out.push(BID + n),
                Act::Deal => out.push(DEAL),
                Act::Pass(set) => {
                    out.push(PASS);
                    out.extend(cards(set));
                }
            }
        }
        out
    }

    /// Restore from `save` output by playing it through. `None` if the data
    /// is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let (head, rest) = data.split_at_checked(3)?;
        let kind = [Kind::Hearts, Kind::Spades].into_iter().find(|&k| k as u8 == head[1])?;
        // Before version 2, every player was what Hard is now.
        let (levels, rest) = match head[0] {
            1 => (&[Level::Hard as u8; 3][..], rest),
            SAVE_VERSION => rest.split_at_checked(3)?,
            _ => return None,
        };
        if head[2] > 1 {
            return None;
        }
        let (seed, rest) = rest.split_at_checked(8)?;
        let (done, mut rest) = rest.split_at_checked(4)?;
        let seed = u64::from_le_bytes(seed.try_into().ok()?);
        let done = u32::from_le_bytes(done.try_into().ok()?) as usize;
        let mut game = Game::new(kind, head[2] == 1, seed);
        for (seat, &level) in levels.iter().enumerate() {
            game.levels[seat + 1] = Level::ALL.into_iter().find(|&l| l as u8 == level)?;
        }
        let mut table = game.table;
        while let Some((&first, more)) = rest.split_first() {
            rest = more;
            let act = match first {
                0..52 => Act::Play(first),
                DEAL => Act::Deal,
                PASS => {
                    let (three, more) = rest.split_at_checked(3)?;
                    rest = more;
                    if three.iter().any(|&c| c >= 52) {
                        return None;
                    }
                    Act::Pass(set(three))
                }
                BID..=77 => Act::Bid(first - BID),
                _ => return None,
            };
            let you = table.turn() == Some(YOU);
            if !table.act(act) {
                return None;
            }
            if game.done.len() < done {
                game.done.push((act, you));
                game.table = table;
            } else {
                game.redo.push((act, you));
            }
        }
        game.redo.reverse();
        (game.done.len() == done).then_some(game)
    }
}

// How a save tells the moves apart. Below 52 is a card.
const BID: u8 = 64;
const DEAL: u8 = 100;
const PASS: u8 = 101;
