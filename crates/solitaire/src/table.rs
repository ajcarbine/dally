//! What every game shares: the cards, the places they can be, and a table that
//! follows whichever rules it was dealt for.

use crate::columns::Columns;
use crate::spider::Spider;
use crate::spread::Spread;
use dally_rng::Rng;

/// 0–51: suit × 13 + rank, suits in the order ♠ ♥ ♣ ♦, rank 0 the ace. Spider
/// goes on to 103 in the same way, going round however many suits it has.
pub type Card = u8;

pub const fn suit(c: Card) -> usize {
    c as usize / 13
}
/// 1 (ace) to 13 (king).
pub const fn rank(c: Card) -> u8 {
    c % 13 + 1
}
pub const fn is_red(c: Card) -> bool {
    suit(c) % 2 == 1
}
/// Whether `c` can sit on `on` in a column.
pub const fn stacks(c: Card, on: Card) -> bool {
    rank(c) + 1 == rank(on) && is_red(c) != is_red(on)
}

// Places a card can be. Columns start at 0. Spider has no free cells, so its ten run on
// past the start of those.
pub const CELLS: usize = 8;
/// One for each suit. In Spider, every finished run goes to the first.
pub const FOUNDATIONS: usize = 12;
/// In Golf and TriPeaks, the pile that cards are played to.
pub const WASTE: usize = 16;
pub const STOCK: usize = 17;
/// Cards taken out of play, in Pyramid.
pub const AWAY: usize = 18;
/// In Golf, TriPeaks, and Pyramid, each card dealt out has a place of its own from here on.
pub const SPOTS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    KlondikeOne,
    KlondikeThree,
    FreeCell,
    Yukon,
    Golf,
    TriPeaks,
    Pyramid,
    SpiderOne,
    SpiderTwo,
    SpiderFour,
}

impl Kind {
    /// In the order they're numbered, which saved games rely on.
    pub const ALL: [Kind; 10] = [
        Kind::KlondikeOne,
        Kind::KlondikeThree,
        Kind::FreeCell,
        Kind::Yukon,
        Kind::Golf,
        Kind::TriPeaks,
        Kind::Pyramid,
        Kind::SpiderOne,
        Kind::SpiderTwo,
        Kind::SpiderFour,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }
    pub fn columns(self) -> usize {
        if self == Kind::FreeCell { 8 } else { 7 }
    }
    /// How many cards it's played with.
    pub fn cards(self) -> usize {
        if self.spider() { 104 } else { 52 }
    }
    pub(crate) fn suits(self) -> usize {
        match self {
            Kind::SpiderOne => 1,
            Kind::SpiderTwo => 2,
            _ => 4,
        }
    }
    pub fn spider(self) -> bool {
        matches!(self, Kind::SpiderOne | Kind::SpiderTwo | Kind::SpiderFour)
    }
    pub(crate) fn draws(self) -> u8 {
        if self == Kind::KlondikeThree { 3 } else { 1 }
    }
    /// Whether cards are cleared from a spread, not moved between columns.
    pub fn spread(self) -> bool {
        matches!(self, Kind::Golf | Kind::TriPeaks | Kind::Pyramid)
    }
}

/// Take `count` cards from one place to another. Drawing from the stock, or
/// turning the waste back over once it's empty, is `Move::DRAW`. So is dealing
/// a card to each column, in Spider. In Pyramid,
/// moving a card to another takes both away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub count: u8,
}

impl Move {
    pub const DRAW: Move = Move { from: STOCK as u8, to: WASTE as u8, count: 0 };

    pub fn new(from: usize, to: usize, count: usize) -> Self {
        Move { from: from as u8, to: to as u8, count: count as u8 }
    }
}

pub fn shuffled(kind: Kind, rng: &mut Rng) -> Vec<Card> {
    let mut deck: Vec<Card> = (0..kind.cards() as Card).collect();
    for i in (1..deck.len()).rev() {
        deck.swap(i, rng.below(i + 1));
    }
    deck
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Columns(Columns),
    Spread(Spread),
    Spider(Spider),
}

/// Ask whichever kind of table this is.
macro_rules! either {
    ($table:expr, $t:ident => $answer:expr) => {
        match $table {
            Table::Columns($t) => $answer,
            Table::Spread($t) => $answer,
            Table::Spider($t) => $answer,
        }
    };
}

impl Table {
    /// `deck` has to be `kind.cards()` long.
    pub fn deal(kind: Kind, deck: &[Card]) -> Self {
        if kind.spider() {
            Table::Spider(Spider::deal(kind, deck))
        } else if kind.spread() {
            Table::Spread(Spread::deal(kind, deck))
        } else {
            Table::Columns(Columns::deal(kind, deck))
        }
    }

    pub fn kind(&self) -> Kind {
        either!(self, t => t.kind)
    }
    pub fn won(&self) -> bool {
        either!(self, t => t.won())
    }
    pub fn legal(&self, m: Move) -> bool {
        either!(self, t => t.legal(m))
    }
    /// Make a move if the rules allow it.
    pub fn play(&mut self, m: Move) -> bool {
        either!(self, t => t.play(m))
    }
    /// Everywhere the last `count` cards of a place can go.
    pub fn targets(&self, from: usize, count: usize) -> Vec<usize> {
        either!(self, t => t.targets(from, count))
    }
    /// Where a tapped card should go.
    pub fn best(&self, from: usize, count: usize) -> Option<usize> {
        either!(self, t => t.best(from, count))
    }
    /// No card can go anywhere, however much is drawn.
    pub fn stuck(&self) -> bool {
        either!(self, t => t.stuck())
    }
    /// Where each card is: place, position within it, face up.
    pub fn layout(&self) -> Vec<(u8, u8, bool)> {
        either!(self, t => t.layout())
    }

    /// The moves that win from here, looking at no more than `limit` positions.
    pub fn solve(&self, limit: usize) -> Option<Vec<Move>> {
        match self {
            Table::Columns(t) => crate::solver::solve(t, limit),
            Table::Spread(t) => t.solve(limit),
            Table::Spider(t) => t.solve(limit),
        }
    }
    /// Whether any card in the columns is face down.
    pub fn hidden(&self) -> bool {
        match self {
            Table::Columns(t) => t.hidden(),
            Table::Spread(_) => false,
            Table::Spider(t) => t.hidden(),
        }
    }
    /// The next move if the game can be won just by putting cards up, drawing
    /// when none can go.
    pub fn finishing_move(&self) -> Option<Move> {
        match self {
            Table::Columns(t) => t.finishing_move(),
            Table::Spread(_) => None,
            Table::Spider(t) => t.finishing_move(),
        }
    }
    /// Whether there's a card in a place with nothing covering it, in the games
    /// dealt to a spread.
    pub fn free(&self, place: usize) -> bool {
        matches!(self, Table::Spread(t) if t.free(place).is_some())
    }
}
