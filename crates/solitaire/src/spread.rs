//! Golf, TriPeaks, and Pyramid: cards are dealt out overlapping, and cleared
//! once nothing covers them.
//!
//! In Golf and TriPeaks they go onto one pile, each one higher or lower than
//! the last. Kings and aces are next to each other in TriPeaks, but not in
//! Golf. In Pyramid they're taken away in pairs that add up to 13, and kings on
//! their own, with as many trips through the stock as you like. Clearing the
//! cards that were dealt out wins, whatever is left in the stock.

use crate::table::{rank, Card, Kind, Move, AWAY, SPOTS, STOCK, WASTE};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    pub(crate) kind: Kind,
    /// The cards dealt out, by row, then the stock in the order it's drawn.
    deck: [Card; 52],
    /// A bit for each card in the deck that hasn't been played.
    left: u64,
    /// The next card to draw. In Pyramid, those before it that are left are the waste.
    next: u8,
    /// Cards played, in order: to the waste, or out of play in Pyramid.
    pile: [Card; 52],
    piled: u8,
}

const fn bit(i: usize) -> u64 {
    1 << i
}

/// How many cards are dealt out.
fn spots(kind: Kind) -> usize {
    if kind == Kind::Golf { 35 } else { 28 }
}

/// The spots that cover this one, as bits.
fn covering(kind: Kind, i: usize) -> u64 {
    // The first of two next to each other, in the row below.
    let pair = |first: usize| bit(first) | bit(first + 1);
    match kind {
        // Rows of seven, each card on the one above it.
        Kind::Golf => if i < 28 { bit(i + 7) } else { 0 },
        // Rows of 3, 6, 9, and 10. Only the last two rows have no gaps.
        Kind::TriPeaks => match i {
            0..3 => pair(3 + i * 2),
            3..9 => pair(9 + (i - 3) + (i - 3) / 2),
            9..18 => pair(i + 9),
            _ => 0,
        },
        // Rows of 1 to 7.
        _ => {
            let row = (0..7).rfind(|r| r * (r + 1) / 2 <= i).unwrap();
            if row < 6 { pair(i + row + 1) } else { 0 }
        }
    }
}

/// Whether a card of rank `a` can be played on one of rank `b`.
fn neighbors(kind: Kind, a: u8, b: u8) -> bool {
    let apart = a.abs_diff(b);
    apart == 1 || (kind == Kind::TriPeaks && apart == 12)
}

impl Spread {
    pub fn deal(kind: Kind, deck: &[Card]) -> Self {
        let mut t = Spread { kind, deck: deck.try_into().expect("one deck"), left: bit(52) - 1, next: spots(kind) as u8, pile: [0; 52], piled: 0 };
        if kind != Kind::Pyramid {
            t.play(Move::DRAW);
        }
        t
    }

    fn has(&self, i: usize) -> bool {
        self.left & bit(i) != 0
    }

    /// The stock and waste that are left, as bits.
    fn talon(&self) -> u64 {
        self.left >> spots(self.kind) << spots(self.kind)
    }

    pub fn won(&self) -> bool {
        self.left == self.talon()
    }

    /// Where in the deck the card on top of the waste is, in Pyramid.
    fn waste(&self) -> Option<usize> {
        (spots(self.kind)..self.next as usize).rfind(|&i| self.has(i))
    }

    /// Where in the deck a place's card is, if it's there with nothing on top of it.
    pub(crate) fn free(&self, place: usize) -> Option<usize> {
        if place == WASTE && self.kind == Kind::Pyramid {
            return self.waste();
        }
        let i = place.checked_sub(SPOTS).filter(|&i| i < spots(self.kind))?;
        (self.has(i) && self.left & covering(self.kind, i) == 0).then_some(i)
    }

    pub fn legal(&self, m: Move) -> bool {
        if m == Move::DRAW {
            return self.talon() != 0;
        }
        let (from, to) = (m.from as usize, m.to as usize);
        if m.count != 1 || from == to {
            return false;
        }
        let Some(card) = self.free(from).map(|i| rank(self.deck[i])) else { return false };
        if self.kind != Kind::Pyramid {
            return to == WASTE && neighbors(self.kind, card, rank(self.pile[self.piled as usize - 1]));
        }
        if to == AWAY { card == 13 } else { self.free(to).is_some_and(|i| card + rank(self.deck[i]) == 13) }
    }

    fn put(&mut self, i: usize) {
        self.left &= !bit(i);
        self.pile[self.piled as usize] = self.deck[i];
        self.piled += 1;
    }

    /// Make a move if the rules allow it.
    pub fn play(&mut self, m: Move) -> bool {
        if !self.legal(m) {
            return false;
        }
        if m != Move::DRAW {
            let mut taken = [self.free(m.from as usize), self.free(m.to as usize)];
            // It's the same pair either way round.
            taken.sort_unstable();
            taken.into_iter().flatten().for_each(|i| self.put(i));
            return true;
        }
        match (self.next as usize..52).find(|&i| self.has(i)) {
            Some(i) => {
                self.next = i as u8 + 1;
                if self.kind != Kind::Pyramid {
                    self.put(i);
                }
            }
            // Turn the waste back over.
            None => self.next = spots(self.kind) as u8,
        }
        true
    }

    fn places(&self) -> impl Iterator<Item = usize> + use<> {
        [WASTE].into_iter().chain(SPOTS..SPOTS + spots(self.kind))
    }

    /// Everywhere the card in a place can go. In Pyramid, that's each card it pairs with.
    pub fn targets(&self, from: usize, count: usize) -> Vec<usize> {
        self.places().chain([AWAY]).filter(|&to| self.legal(Move::new(from, to, count))).collect()
    }

    /// Where a tapped card should go, if there's only one choice.
    pub fn best(&self, from: usize, count: usize) -> Option<usize> {
        match self.targets(from, count)[..] {
            [to] => Some(to),
            _ => None,
        }
    }

    /// No card can go anywhere, however much is drawn.
    pub fn stuck(&self) -> bool {
        let mut t = *self;
        !self.won()
            && !(0..=52).any(|_| {
                let moves = t.places().any(|from| !t.targets(from, 1).is_empty());
                t.play(Move::DRAW);
                moves
            })
    }

    /// Where each of the 52 cards is: place, position within it, face up.
    pub fn layout(&self) -> Vec<(u8, u8, bool)> {
        let mut out = vec![(0, 0, true); 52];
        let pile = if self.kind == Kind::Pyramid { AWAY } else { WASTE };
        for (i, &c) in self.pile[..self.piled as usize].iter().enumerate() {
            out[c as usize] = (pile as u8, i as u8, true);
        }
        let talon = spots(self.kind);
        let count = |from: usize, to: usize| (from..to).filter(|&i| self.has(i)).count() as u8;
        for i in (0..52).filter(|&i| self.has(i)) {
            out[self.deck[i] as usize] = if i < talon {
                ((SPOTS + i) as u8, 0, true)
            } else if i < self.next as usize {
                (WASTE as u8, count(talon, i), true)
            } else {
                // The next card to draw is on top.
                (STOCK as u8, count(i + 1, 52), false)
            };
        }
        out
    }

    /// The moves that win from here, looking at no more than `limit` positions.
    ///
    /// Unlike the column games', this search skips nothing, so if it ends
    /// before the limit without a win, there isn't one.
    pub(crate) fn solve(&self, limit: usize) -> Option<Vec<Move>> {
        let steps = if self.kind == Kind::Pyramid { self.search_pyramid(limit) } else { self.search_pile(limit) }?;
        // Fill in the draws that Pyramid's steps leave out.
        let mut t = *self;
        let mut out = Vec::new();
        for (a, b) in steps {
            let place = |i: usize| if i < spots(self.kind) { SPOTS + i } else { WASTE };
            for i in [a, b].into_iter().filter(|&i| self.kind == Kind::Pyramid && (spots(self.kind)..52).contains(&i)) {
                while t.waste() != Some(i) {
                    t.play(Move::DRAW);
                    out.push(Move::DRAW);
                }
            }
            let m = match (a, b) {
                (DRAW, _) => Move::DRAW,
                (a, NONE) => Move::new(place(a), if self.kind == Kind::Pyramid { AWAY } else { WASTE }, 1),
                (a, b) => Move::new(place(a), place(b), 1),
            };
            t.play(m).then(|| out.push(m))?;
        }
        Some(out)
    }

    /// Golf and TriPeaks. What's left, how much is drawn, and the last rank
    /// played are all that matter.
    fn search_pile(&self, limit: usize) -> Option<Vec<Step>> {
        let n = spots(self.kind);
        let covers: Vec<u64> = (0..n).map(|i| covering(self.kind, i)).collect();
        let key = |left: u64, top: u8| left | (top as u64) << 52;
        let top = rank(self.pile[self.piled as usize - 1]);
        search(key(self.left, top), limit, |at, out| {
            let (left, top) = (at & (bit(52) - 1), (at >> 52) as u8);
            if left & (bit(n) - 1) == 0 {
                return true;
            }
            // The last one added is tried first, so draw only when nothing else works,
            // and clear the cards that cover the most first.
            let stock = left >> n << n;
            if stock != 0 {
                let i = stock.trailing_zeros() as usize;
                out.push((key(left & !bit(i), rank(self.deck[i])), (DRAW, NONE)));
            }
            for i in (0..n).filter(|&i| left & bit(i) != 0 && left & covers[i] == 0) {
                let r = rank(self.deck[i]);
                if neighbors(self.kind, r, top) {
                    out.push((key(left & !bit(i), r), (i, NONE)));
                }
            }
            false
        })
    }

    /// Pyramid. Every card in the stock can be reached from anywhere, so only
    /// what's left matters.
    fn search_pyramid(&self, limit: usize) -> Option<Vec<Step>> {
        let n = spots(self.kind);
        let covers: Vec<u64> = (0..n).map(|i| covering(self.kind, i)).collect();
        // Everything on top of each card, directly or not. Pairs can't include one of these.
        let mut above = covers.clone();
        for i in (0..n).rev() {
            above[i] |= (0..n).filter(|&j| covers[i] & bit(j) != 0).fold(0, |all, j| all | above[j]);
        }
        let r = |i: usize| rank(self.deck[i]);
        let partners: Vec<u64> = (0..n)
            .map(|i| {
                (0..52)
                    .filter(|&j| r(i) + r(j) == 13 && above[i] & bit(j) == 0 && (j >= n || above[j] & bit(i) == 0))
                    .fold(0, |all, j| all | bit(j))
            })
            .collect();
        search(self.left, limit, |left, out| {
            if left & (bit(n) - 1) == 0 {
                return true;
            }
            let dealt = || (0..n).filter(|&i| left & bit(i) != 0);
            if dealt().any(|i| r(i) != 13 && left & partners[i] == 0) {
                return false;
            }
            let free = dealt().filter(|&i| left & covers[i] == 0).fold(0, |all, i| all | bit(i));
            for i in (0..n).filter(|&i| free & bit(i) != 0) {
                if r(i) == 13 {
                    // Taking a king away can't hurt.
                    out.clear();
                    out.push((left & !bit(i), (i, NONE)));
                    return false;
                }
                // Pairs within the pyramid go last, to be tried first. They clear two.
                let pairs = left & partners[i];
                for j in (n..52).filter(|&j| pairs & bit(j) != 0) {
                    out.push((left & !bit(i) & !bit(j), (i, j)));
                }
            }
            for i in (0..n).filter(|&i| free & bit(i) != 0) {
                for j in (i + 1..n).filter(|&j| free & partners[i] & bit(j) != 0) {
                    out.push((left & !bit(i) & !bit(j), (i, j)));
                }
            }
            false
        })
    }
}

/// The cards a step takes, by where they are in the deck.
type Step = (usize, usize);
const NONE: usize = 98;
const DRAW: usize = 99;

/// Depth first, skipping positions already seen. `expand` adds the positions
/// that follow from one, best last, or returns true if it's won.
fn search(start: u64, limit: usize, mut expand: impl FnMut(u64, &mut Vec<(u64, Step)>) -> bool) -> Option<Vec<Step>> {
    let mut seen = HashSet::from([start]);
    // Each position, the one before it, and the step between them.
    let mut nodes = vec![(start, 0, (NONE, NONE))];
    let mut stack = vec![0];
    let mut next = Vec::new();
    while let Some(at) = stack.pop() {
        next.clear();
        if expand(nodes[at].0, &mut next) {
            let mut steps = Vec::new();
            let mut at = at;
            while at != 0 {
                steps.push(nodes[at].2);
                at = nodes[at].1;
            }
            steps.reverse();
            return Some(steps);
        }
        for &(state, step) in &next {
            if seen.insert(state) {
                stack.push(nodes.len());
                nodes.push((state, at, step));
            }
        }
        if nodes.len() >= limit {
            return None;
        }
    }
    None
}
