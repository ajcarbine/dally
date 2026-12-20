//! The cards on the table and the rules for moving them.

use dally_rng::Rng;

/// 0–51: suit × 13 + rank, suits in the order ♠ ♥ ♣ ♦, rank 0 the ace.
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

// Places a card can be.
pub const CELLS: usize = 8;
pub const FOUNDATIONS: usize = 12;
pub const WASTE: usize = 16;
pub const STOCK: usize = 17;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    KlondikeOne,
    KlondikeThree,
    FreeCell,
}

impl Kind {
    pub fn from_u8(v: u8) -> Option<Self> {
        [Kind::KlondikeOne, Kind::KlondikeThree, Kind::FreeCell].get(v as usize).copied()
    }
    pub fn columns(self) -> usize {
        if self == Kind::FreeCell { 8 } else { 7 }
    }
    fn draws(self) -> u8 {
        if self == Kind::KlondikeThree { 3 } else { 1 }
    }
}

/// Take `count` cards from one place to another. Drawing from the stock, or
/// turning the waste back over once it's empty, is `Move::DRAW`.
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

/// Six face-down cards under a full king-to-ace run is the longest there can be.
const LONGEST: usize = 19;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Column {
    cards: [Card; LONGEST],
    len: u8,
    /// How many, from the top, are still face down.
    pub down: u8,
}

impl Column {
    pub fn cards(&self) -> &[Card] {
        &self.cards[..self.len as usize]
    }
    /// How many cards at the end form a run that can move together.
    pub fn run(&self) -> usize {
        let up = &self.cards()[self.down as usize..];
        if up.is_empty() {
            return 0;
        }
        1 + up.windows(2).rev().take_while(|w| stacks(w[1], w[0])).count()
    }
    fn push(&mut self, c: Card) {
        self.cards[self.len as usize] = c;
        self.len += 1;
    }
    /// Drop the last `n` cards, turning over the one they uncover.
    fn cut(&mut self, n: usize) {
        for _ in 0..n {
            self.len -= 1;
            self.cards[self.len as usize] = 0;
        }
        if self.len > 0 {
            self.down = self.down.min(self.len - 1);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    pub(crate) kind: Kind,
    pub(crate) cols: [Column; 8],
    pub(crate) cells: [Option<Card>; 4],
    /// Cards on each suit's foundation, so also the rank of the top one.
    pub(crate) up: [u8; 4],
    /// Waste then stock, in the order they're drawn. Turning the waste over
    /// keeps that order, so it only resets `waste`.
    talon: [Card; 24],
    talon_len: u8,
    pub(crate) waste: u8,
}

pub fn shuffled(rng: &mut Rng) -> [Card; 52] {
    let mut deck = std::array::from_fn(|i| i as Card);
    for i in (1..52).rev() {
        deck.swap(i, rng.below(i + 1));
    }
    deck
}

impl Table {
    pub fn deal(kind: Kind, deck: &[Card; 52]) -> Self {
        let mut t = Table {
            kind,
            cols: [Column::default(); 8],
            cells: [None; 4],
            up: [0; 4],
            talon: [0; 24],
            talon_len: 0,
            waste: 0,
        };
        if kind == Kind::FreeCell {
            for (i, &c) in deck.iter().enumerate() {
                t.cols[i % 8].push(c);
            }
        } else {
            let (columns, talon) = deck.split_at(28);
            let mut cards = columns.iter();
            for (i, col) in t.cols[..7].iter_mut().enumerate() {
                cards.by_ref().take(i + 1).for_each(|&c| col.push(c));
                col.down = i as u8;
            }
            t.talon.copy_from_slice(talon);
            t.talon_len = 24;
        }
        t
    }

    pub fn won(&self) -> bool {
        self.up == [13; 4]
    }

    pub(crate) fn talon(&self) -> &[Card] {
        &self.talon[..self.talon_len as usize]
    }

    /// The last `count` cards in a place, if they're there and can move together.
    pub(crate) fn lift(&self, from: usize, count: usize) -> Option<Card> {
        if from < CELLS {
            let col = &self.cols[from];
            return (1..=col.run()).contains(&count).then(|| col.cards()[col.cards().len() - count]);
        }
        if count != 1 {
            return None;
        }
        match from {
            CELLS..FOUNDATIONS => self.cells[from - CELLS],
            FOUNDATIONS..WASTE => {
                let s = from - FOUNDATIONS;
                (self.up[s] > 0).then(|| (s * 13) as Card + self.up[s] - 1)
            }
            WASTE => self.waste.checked_sub(1).map(|i| self.talon[i as usize]),
            _ => None,
        }
    }

    /// The most cards that can move at once. In FreeCell each one needs
    /// somewhere to wait: a free cell, or an empty column that isn't the target.
    pub(crate) fn capacity(&self, to: usize) -> usize {
        if self.kind != Kind::FreeCell {
            return 13;
        }
        let cells = self.cells.iter().filter(|c| c.is_none()).count();
        let empty = (0..8).filter(|&i| i != to && self.cols[i].len == 0).count();
        (cells + 1) << empty
    }

    pub fn legal(&self, m: Move) -> bool {
        if m == Move::DRAW {
            return self.talon_len > 0;
        }
        let (from, to, count) = (m.from as usize, m.to as usize, m.count as usize);
        let Some(card) = self.lift(from, count) else { return false };
        let freecell = self.kind == Kind::FreeCell;
        if from == to || (freecell && from >= FOUNDATIONS) {
            return false;
        }
        match to {
            0..CELLS if to < self.kind.columns() => {
                let fits = match self.cols[to].cards().last() {
                    Some(&on) => stacks(card, on),
                    None => freecell || rank(card) == 13,
                };
                fits && count <= self.capacity(to)
            }
            CELLS..FOUNDATIONS => freecell && from < CELLS && count == 1 && self.cells[to - CELLS].is_none(),
            FOUNDATIONS..WASTE => {
                let s = to - FOUNDATIONS;
                count == 1 && from != to && suit(card) == s && self.up[s] + 1 == rank(card)
            }
            _ => false,
        }
    }

    /// Make a move if the rules allow it.
    pub fn play(&mut self, m: Move) -> bool {
        if !self.legal(m) {
            return false;
        }
        if m == Move::DRAW {
            self.waste = if self.waste == self.talon_len {
                0
            } else {
                (self.waste + self.kind.draws()).min(self.talon_len)
            };
            return true;
        }
        let (from, to, count) = (m.from as usize, m.to as usize, m.count as usize);
        let mut held = [0; 13];
        match from {
            0..CELLS => {
                let cards = self.cols[from].cards();
                held[..count].copy_from_slice(&cards[cards.len() - count..]);
                self.cols[from].cut(count);
            }
            CELLS..FOUNDATIONS => held[0] = self.cells[from - CELLS].take().unwrap(),
            FOUNDATIONS..WASTE => {
                held[0] = self.lift(from, 1).unwrap();
                self.up[from - FOUNDATIONS] -= 1;
            }
            _ => {
                self.waste -= 1;
                let at = self.waste as usize;
                held[0] = self.talon[at];
                self.talon.copy_within(at + 1.., at);
                self.talon_len -= 1;
                self.talon[self.talon_len as usize] = 0;
            }
        }
        match to {
            0..CELLS => held[..count].iter().for_each(|&c| self.cols[to].push(c)),
            CELLS..FOUNDATIONS => self.cells[to - CELLS] = Some(held[0]),
            _ => self.up[to - FOUNDATIONS] += 1,
        }
        true
    }

    /// Everywhere the last `count` cards of a place can go.
    pub fn targets(&self, from: usize, count: usize) -> Vec<usize> {
        (0..WASTE).filter(|&to| self.legal(Move::new(from, to, count))).collect()
    }

    /// Where a tapped card should go: up to the foundation, else onto another
    /// card, else an empty column, else a free cell.
    pub fn best(&self, from: usize, count: usize) -> Option<usize> {
        if (FOUNDATIONS..WASTE).contains(&from) {
            return None;
        }
        let whole = from < CELLS && self.cols[from].cards().len() == count;
        self.targets(from, count)
            .into_iter()
            .filter(|&to| !(whole && to < CELLS && self.cols[to].len == 0))
            .min_by_key(|&to| match to {
                FOUNDATIONS..WASTE => 0,
                0..CELLS if self.cols[to].len > 0 => 1,
                0..CELLS => 2,
                _ => 3,
            })
    }

    /// The same table with the stock drawn to a given waste size.
    pub(crate) fn drawn_to(&self, waste: u8) -> Table {
        Table { waste, ..*self }
    }

    /// Each (draws, waste size) that drawing over and over passes through,
    /// starting with no draws at all.
    pub(crate) fn passes(&self) -> Vec<(u8, u8)> {
        let mut t = *self;
        let mut seen = 0u32;
        let mut out = Vec::new();
        while seen & (1 << t.waste) == 0 {
            seen |= 1 << t.waste;
            out.push((out.len() as u8, t.waste));
            if !t.play(Move::DRAW) {
                break;
            }
        }
        out
    }

    /// No card can go anywhere, however much is drawn. Shuffling a whole
    /// column into an empty one doesn't count as a move.
    pub fn stuck(&self) -> bool {
        let moves = |t: &Table, from: usize, count: usize| {
            let whole = from < CELLS && t.cols[from].cards().len() == count;
            t.targets(from, count).into_iter().any(|to| !(whole && to < CELLS && t.cols[to].len == 0))
        };
        !self.won()
            && !(0..WASTE).any(|from| (1..=13).any(|n| moves(self, from, n)))
            && !self.passes().into_iter().any(|(_, waste)| moves(&self.drawn_to(waste), WASTE, 1))
    }

    /// The next move if the game can be won just by putting cards up, drawing
    /// when none can go.
    pub fn finishing_move(&self) -> Option<Move> {
        let mut t = *self;
        let mut first = None;
        let mut idle = 0;
        while !t.won() {
            let up = (0..FOUNDATIONS).chain([WASTE]).find_map(|from| {
                let c = t.lift(from, 1)?;
                let m = Move::new(from, FOUNDATIONS + suit(c), 1);
                t.legal(m).then_some(m)
            });
            idle = if up.is_some() { 0 } else { idle + 1 };
            let m = up.unwrap_or(Move::DRAW);
            if idle > 50 || !t.play(m) {
                return None;
            }
            first.get_or_insert(m);
        }
        first
    }

    /// Whether any card in the columns is face down.
    pub fn hidden(&self) -> bool {
        self.cols.iter().any(|col| col.down > 0)
    }

    /// Where each of the 52 cards is: place, position within it, face up.
    pub fn layout(&self) -> [(u8, u8, bool); 52] {
        let mut out = [(0, 0, true); 52];
        for (p, col) in self.cols.iter().enumerate() {
            for (i, &c) in col.cards().iter().enumerate() {
                out[c as usize] = (p as u8, i as u8, i >= col.down as usize);
            }
        }
        for (i, c) in self.cells.iter().enumerate() {
            if let Some(c) = c {
                out[*c as usize] = ((CELLS + i) as u8, 0, true);
            }
        }
        for (s, &n) in self.up.iter().enumerate() {
            for r in 0..n {
                out[s * 13 + r as usize] = ((FOUNDATIONS + s) as u8, r, true);
            }
        }
        let waste = self.waste as usize;
        for (i, &c) in self.talon().iter().enumerate() {
            out[c as usize] = if i < waste {
                (WASTE as u8, i as u8, true)
            } else {
                // The next card to draw is on top.
                (STOCK as u8, (self.talon().len() - 1 - i) as u8, false)
            };
        }
        out
    }
}
