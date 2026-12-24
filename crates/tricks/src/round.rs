//! One hand of thirteen tricks, and the rules for playing to them.

use crate::cards::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Hearts,
    Spades,
}

/// The cards played to a trick, in order from whoever led.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Trick {
    pub leader: u8,
    pub len: u8,
    pub cards: [Card; 4],
}

impl Trick {
    pub fn played(&self) -> &[Card] {
        &self.cards[..self.len as usize]
    }
    pub fn suit(&self) -> usize {
        suit(self.cards[0])
    }
    pub fn seat(&self, at: usize) -> usize {
        (self.leader as usize + at) % 4
    }
    /// The seat that's winning, and its card. The trick can't be empty.
    pub fn best(&self, kind: Kind) -> (usize, Card) {
        let mut at = 0;
        for (i, &c) in self.played().iter().enumerate().skip(1) {
            if beats(kind, c, self.cards[at]) {
                at = i;
            }
        }
        (self.seat(at), self.cards[at])
    }
    pub fn points(&self) -> u8 {
        self.played().iter().map(|&c| points(c)).sum()
    }
}

/// Whether `c`, played later, takes the trick from `best`.
pub fn beats(kind: Kind, c: Card, best: Card) -> bool {
    if suit(c) == suit(best) { c > best } else { kind == Kind::Spades && suit(c) == SPADES }
}

/// What a card costs in Hearts.
pub fn points(c: Card) -> u8 {
    if c == QUEEN_OF_SPADES { 13 } else { (suit(c) == HEARTS) as u8 }
}

pub const NO_BID: u8 = 255;
pub const NIL: u8 = 0;

/// Seats are 0–3 clockwise: you, then left, across, and right. In Spades, the
/// seats across from each other are partners.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Round {
    pub kind: Kind,
    pub hands: [Set; 4],
    /// The cards each seat has played.
    pub played: [Set; 4],
    pub trick: Trick,
    /// The trick before this one.
    pub last: Trick,
    /// The suits each seat has shown it has none of, as bits.
    pub voids: [u8; 4],
    /// Tricks taken.
    pub tricks: [u8; 4],
    /// Points taken, in Hearts.
    pub points: [u8; 4],
    /// Bids, in Spades.
    pub bids: [u8; 4],
    /// Whether hearts (or spades) have been played, so they can be led.
    pub broken: bool,
}

impl Round {
    pub fn new(kind: Kind, hands: [Set; 4], leader: usize) -> Self {
        Round {
            kind,
            hands,
            played: [0; 4],
            trick: Trick { leader: leader as u8, ..Trick::default() },
            last: Trick::default(),
            voids: [0; 4],
            tricks: [0; 4],
            points: [0; 4],
            bids: [NO_BID; 4],
            broken: false,
        }
    }

    /// The suit that has to be broken before it can be led.
    fn held_back(&self) -> usize {
        if self.kind == Kind::Hearts { HEARTS } else { SPADES }
    }
    pub fn turn(&self) -> usize {
        self.trick.seat(self.trick.len as usize)
    }
    pub fn gone(&self) -> Set {
        self.played[0] | self.played[1] | self.played[2] | self.played[3]
    }
    pub fn done(&self) -> bool {
        self.tricks.iter().sum::<u8>() == 13
    }

    /// The cards the seat whose turn it is may play.
    pub fn legal(&self) -> Set {
        let hand = self.hands[self.turn()];
        let or_all = |set: Set| if set != 0 { set } else { hand };
        let opening = self.kind == Kind::Hearts && self.tricks == [0; 4];
        if self.trick.len == 0 {
            if opening {
                return or_all(hand & only(TWO_OF_CLUBS));
            }
            return if self.broken { hand } else { or_all(hand & !all_of(self.held_back())) };
        }
        let following = hand & all_of(self.trick.suit());
        if following != 0 {
            following
        } else if opening {
            // No points on the first trick.
            or_all(hand & !all_of(HEARTS) & !only(QUEEN_OF_SPADES))
        } else {
            hand
        }
    }

    /// Play a legal card, and settle the trick if it's the fourth.
    pub fn play(&mut self, c: Card) {
        let seat = self.turn();
        let held_back = self.held_back();
        if self.trick.len == 0 {
            if suit(c) == held_back && !self.broken {
                // Only allowed with nothing else in hand.
                self.voids[seat] |= 0b1111 & !(1 << held_back);
            }
            self.trick.cards = [0; 4];
        } else if suit(c) != self.trick.suit() {
            self.voids[seat] |= 1 << self.trick.suit();
        }
        self.broken |= suit(c) == held_back;
        self.hands[seat] &= !only(c);
        self.played[seat] |= only(c);
        self.trick.cards[self.trick.len as usize] = c;
        self.trick.len += 1;
        if self.trick.len == 4 {
            let (winner, _) = self.trick.best(self.kind);
            self.tricks[winner] += 1;
            if self.kind == Kind::Hearts {
                self.points[winner] += self.trick.points();
            }
            self.last = self.trick;
            self.trick = Trick { leader: winner as u8, ..Trick::default() };
        }
    }

    /// What the hand adds to each seat's score in Hearts. Taking every point
    /// gives them to everyone else instead.
    pub fn hearts_result(&self) -> [i32; 4] {
        match self.points.iter().position(|&p| p == 26) {
            Some(moon) => std::array::from_fn(|s| if s == moon { 0 } else { 26 }),
            None => self.points.map(i32::from),
        }
    }

    /// Whether someone has taken every point, in Hearts.
    pub fn moon(&self) -> Option<usize> {
        self.points.iter().position(|&p| p == 26)
    }

    /// The tricks a side in Spades bid and, of those that count toward it,
    /// took. A nil bidder's tricks don't help their partner.
    pub fn contract(&self, side: usize) -> (u8, u8) {
        let counted = [side, side + 2].into_iter().filter(|&s| self.bids[s] != NIL);
        counted.fold((0, 0), |(bid, took), s| (bid + self.bids[s], took + self.tricks[s]))
    }

    /// What the hand is worth to a side in Spades, and its extra tricks. Those
    /// are worth 1 each here; the penalty for ten of them is the game's.
    pub fn spades_result(&self, side: usize) -> (i32, u8) {
        let (bid, took) = self.contract(side);
        let mut score = if took >= bid { 10 } else { -10 } * i32::from(bid);
        let mut extra = took.saturating_sub(bid);
        for s in [side, side + 2] {
            if self.bids[s] == NIL {
                score += if self.tricks[s] == 0 { 100 } else { -100 };
                extra += self.tricks[s];
            }
        }
        (score + i32::from(extra), extra)
    }
}
