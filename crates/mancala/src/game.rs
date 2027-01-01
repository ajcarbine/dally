//! A whole game, with unlimited undo and redo. Every move is kept as a list, so undo plays it again
//! from the start and stops sooner.

use crate::board::{Board, PITS, Sown, hollow};
use crate::player::{self, Level, Why};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;
/// The person's side, against the computer.
pub const YOU: usize = 0;
/// Stones that each pit can start with.
pub const STONES: std::ops::RangeInclusive<u8> = 3..=6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Two people, and no computer player.
    pub two: bool,
    /// How well the computer plays. Kept with two people too, for the next game.
    pub level: Level,
    /// In each pit at the start.
    pub stones: u8,
    /// The side that goes first.
    pub first: usize,
}

/// A move that's been made, or could be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    /// The hollow it was sown from.
    pub from: usize,
    /// Where each stone landed, in order.
    pub path: Vec<usize>,
    pub sown: Sown,
}

#[derive(Clone, Debug)]
pub struct Game {
    settings: Settings,
    seed: u64,
    board: Board,
    turn: usize,
    last: Option<Move>,
    /// The pits sown from so far, and by which side.
    done: Vec<(usize, u8)>,
    /// What undo took back, latest first.
    redo: Vec<(usize, u8)>,
}

impl Game {
    pub fn new(settings: Settings, seed: u64) -> Self {
        let (board, turn) = (Board::new(settings.stones), settings.first);
        Game { settings, seed, board, turn, last: None, done: Vec::new(), redo: Vec::new() }
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }
    pub fn board(&self) -> &Board {
        &self.board
    }
    pub fn over(&self) -> bool {
        self.board.over()
    }
    /// The side whose turn it is, until the game is over.
    pub fn turn(&self) -> Option<usize> {
        (!self.over()).then_some(self.turn)
    }
    /// Whether it's a person's turn.
    pub fn yours(&self) -> bool {
        self.turn().is_some_and(|side| self.is_person(side))
    }
    fn is_person(&self, side: usize) -> bool {
        self.settings.two || side == YOU
    }
    /// The last move made.
    pub fn last(&self) -> Option<&Move> {
        self.last.as_ref()
    }
    pub fn can_undo(&self) -> bool {
        self.done.iter().any(|&(side, _)| self.is_person(side))
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// What sowing from a pit would do, for whoever's turn it is.
    pub fn look(&self, pit: usize) -> Option<Move> {
        let side = self.turn().filter(|_| pit < PITS)?;
        let path = self.board.path(side, pit).collect();
        let sown = self.board.clone().sow(side, pit)?;
        Some(Move { from: hollow(side, pit), path, sown })
    }

    fn apply(&mut self, pit: usize) -> bool {
        let Some(next) = self.look(pit) else { return false };
        self.board.sow(self.turn, pit);
        self.done.push((self.turn, pit as u8));
        if !next.sown.again {
            self.turn = 1 - self.turn;
        }
        self.last = Some(next);
        true
    }

    /// A person's move.
    pub fn sow(&mut self, pit: usize) -> bool {
        let ok = self.yours() && self.apply(pit);
        if ok {
            self.redo.clear();
        }
        ok
    }

    /// The computer's move. False if it's not its turn.
    pub fn step(&mut self) -> bool {
        if self.yours() || self.over() {
            return false;
        }
        let pit = player::choose(&self.board, self.turn, self.settings.level, &mut self.rng());
        self.apply(pit)
    }

    /// The same after undo, so the computer does the same again if you do.
    fn rng(&self) -> Rng {
        let hash = self.board.0.iter().fold(self.done.len() as u64, |h, &n| (h ^ u64::from(n)).wrapping_mul(0x100_0000_01B3));
        Rng::new(self.seed ^ hash)
    }

    /// Take back a person's last move, and anything the computer has done since.
    pub fn undo(&mut self) -> bool {
        let at = self.done.iter().rposition(|&(side, _)| self.is_person(side));
        at.is_some_and(|at| self.back_to(at))
    }

    /// Back to the first thing a person did. Redo plays it all again.
    pub fn restart(&mut self) -> bool {
        let at = self.done.iter().position(|&(side, _)| self.is_person(side));
        at.is_some_and(|at| self.back_to(at))
    }

    fn back_to(&mut self, at: usize) -> bool {
        let kept = self.done.drain(..at).collect::<Vec<_>>();
        self.redo.extend(self.done.drain(..).rev());
        (self.board, self.turn, self.last) = (Board::new(self.settings.stones), self.settings.first, None);
        for (_, pit) in kept {
            self.apply(pit.into());
        }
        true
    }

    /// A person's next move again, and what the computer did after it.
    pub fn redo(&mut self) -> bool {
        let Some((_, pit)) = self.redo.pop() else { return false };
        self.apply(pit.into());
        let two = self.settings.two;
        while let Some((_, pit)) = self.redo.pop_if(|&mut (side, _)| !two && side != YOU) {
            self.apply(pit.into());
        }
        true
    }

    /// The pit the best computer player would sow from in a person's place, and why.
    pub fn hint(&self) -> Option<(usize, Why)> {
        let side = self.turn().filter(|_| self.yours())?;
        let pit = player::choose(&self.board, side, Level::Hard, &mut self.rng());
        Some((pit, player::why(&self.board, side, pit)))
    }

    pub fn save(&self) -> Vec<u8> {
        let Settings { two, level, stones, first } = self.settings;
        let mut out = vec![SAVE_VERSION, two.into(), level as u8, stones, first as u8];
        out.extend(self.seed.to_le_bytes());
        out.extend((self.done.len() as u32).to_le_bytes());
        out.extend(self.done.iter().chain(self.redo.iter().rev()).map(|&(_, pit)| pit));
        out
    }

    /// Restore from `save` output by playing it through. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let (&[version, two, level, stones, first], rest) = data.split_first_chunk()?;
        let (&seed, rest) = rest.split_first_chunk()?;
        let (&done, moves) = rest.split_first_chunk()?;
        if version != SAVE_VERSION || two > 1 || first > 1 || !STONES.contains(&stones) {
            return None;
        }
        let settings = Settings { two: two == 1, level: Level::from_u8(level)?, stones, first: first.into() };
        let mut game = Game::new(settings, u64::from_le_bytes(seed));
        let done = u32::from_le_bytes(done) as usize;
        if done > moves.len() || !moves.iter().all(|&pit| game.apply(pit.into())) {
            return None;
        }
        if done < moves.len() {
            game.back_to(done);
        }
        Some(game)
    }
}
