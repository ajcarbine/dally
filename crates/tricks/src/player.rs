//! The computer players. Each one deals out the cards it can't see at random,
//! many times over, in ways that fit what's been played. It tries each card it
//! could play in every one of those deals, lets the simple players finish the
//! hand, and picks the card that does best on average.

use crate::cards::*;
use crate::round::{Kind, NIL, NO_BID, Round};
use crate::simple;
use dally_rng::Rng;

/// Everything a seat can know, and nothing more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct View {
    pub seat: usize,
    /// The hand so far. Everyone else's cards are left out.
    round: Round,
    /// The cards this seat passed, for whoever is still holding them.
    known: [Set; 4],
    /// Scores before this hand. In Spades, partners have the same.
    scores: [i32; 4],
    /// The score that ends the game.
    target: i32,
}

/// How well a computer player plays. It belongs to the seat, not the [`View`]:
/// it changes what a player makes of what it sees, never what it can see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// Follows a few fixed rules, and doesn't count cards. Never bids nil.
    Easy,
    Medium,
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

    /// How many deals to imagine for each card played.
    fn deals(self) -> usize {
        if self == Level::Hard { 240 } else { 15 }
    }

    /// How far to bid below what it expects to take, and how much better than
    /// that a nil has to look. Weaker play needs more room.
    fn caution(self) -> (f32, f32) {
        if self == Level::Hard { (0.1, 40.0) } else { (0.4, 70.0) }
    }
}

/// How many deals to imagine for the other decisions.
const PASS_DEALS: usize = 50;
const BID_DEALS: usize = 200;

impl View {
    /// What `seat` can see of a hand. `gave` is what it passed, and to whom.
    pub fn new(seat: usize, round: &Round, gave: Option<(usize, Set)>, scores: [i32; 4], target: i32) -> Self {
        let mut round = *round;
        for (s, hand) in round.hands.iter_mut().enumerate() {
            if s != seat {
                *hand = 0;
            }
        }
        let mut known = [0; 4];
        if let Some((to, cards)) = gave {
            known[to] = cards & !round.played[to];
        }
        View { seat, round, known, scores, target }
    }

    pub fn hand(&self) -> Set {
        self.round.hands[self.seat]
    }

    /// Random numbers that depend only on what this seat can see. They can't
    /// give anything away, and the same position always gets the same answer.
    fn rng(&self) -> Rng {
        let r = &self.round;
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29);
        mix(self.seat as u64);
        mix(self.hand());
        r.played.iter().for_each(|&p| mix(p));
        r.bids.iter().for_each(|&b| mix(b.into()));
        Rng::new(h)
    }

    /// Deal out the unseen cards, in a way that fits what's been played.
    pub fn imagine(&self, rng: &mut Rng) -> Round {
        if self.round.kind == Kind::Hearts || self.round.bids == [NO_BID; 4] {
            return self.deal(rng);
        }
        // Of a few deals, the one that fits the bids best.
        let misfit = |r: &Round| {
            let off = |s: usize| {
                let hand = r.hands[s] | r.played[s];
                match r.bids[s] {
                    NO_BID => 0.0,
                    NIL => {
                        let big = hand & all_of(SPADES) & above(QUEEN_OF_SPADES - 2);
                        simple::strength(hand) + 2.0 * big.count_ones() as f32
                    }
                    bid => (simple::strength(hand) - f32::from(bid)).abs(),
                }
            };
            (0..4).filter(|&s| s != self.seat).map(off).sum::<f32>()
        };
        let mut best = self.deal(rng);
        let mut least = misfit(&best);
        for _ in 0..3 {
            let next = self.deal(rng);
            let off = misfit(&next);
            if off < least {
                (best, least) = (next, off);
            }
        }
        best
    }

    fn deal(&self, rng: &mut Rng) -> Round {
        let mut r = self.round;
        let mut unseen = ALL & !self.hand() & !r.gone();
        let mut room = [0; 4];
        for s in 0..4 {
            if s != self.seat {
                r.hands[s] = self.known[s];
                unseen &= !self.known[s];
                room[s] = 13 - (r.played[s] | r.hands[s]).count_ones() as usize;
            }
        }
        let could = |s: usize, c: Card| s != self.seat && r.voids[s] & (1 << suit(c)) == 0;
        let mut pile = [0; 39];
        let mut n = 0;
        for c in cards(unseen) {
            pile[n] = c;
            n += 1;
        }
        for i in (1..n).rev() {
            pile.swap(i, rng.below(i + 1));
        }
        // Cards that fewer people could have go first, while there's room.
        pile[..n].sort_by_key(|&c| (0..4).filter(|&s| could(s, c)).count());
        let mut dealt = [0; 4];
        for &c in &pile[..n] {
            let open = |s: usize| if could(s, c) { room[s] } else { 0 };
            let total: usize = (0..4).map(open).sum();
            if total > 0 {
                let mut pick = rng.below(total);
                let to = (0..4).find(|&s| {
                    let here = pick < open(s);
                    pick = pick.wrapping_sub(open(s));
                    here
                });
                let to = to.unwrap();
                dealt[to] |= only(c);
                room[to] -= 1;
            } else {
                make_room(c, &mut dealt, &mut room, &could);
            }
        }
        for s in 0..4 {
            r.hands[s] |= dealt[s];
        }
        r
    }

    /// How good a finished hand is for this seat.
    fn worth(&self, r: &Round) -> f32 {
        match r.kind {
            Kind::Hearts => {
                let result = r.hearts_result();
                let mine = result[self.seat] as f32;
                let others = (result.iter().sum::<i32>() as f32 - mine) / 3.0;
                let mut worth = others - mine;
                let total: [i32; 4] = std::array::from_fn(|s| self.scores[s] + result[s]);
                if total.iter().any(|&t| t >= self.target) {
                    let first = total.iter().all(|&t| t >= total[self.seat]);
                    worth += if first { 20.0 } else { -20.0 };
                }
                worth
            }
            Kind::Spades => {
                let side = self.seat % 2;
                let [us, them] = [side, 1 - side].map(|side| {
                    let (score, extra) = r.spades_result(side);
                    // Every ten extra tricks cost 100, so each is worth about -9.
                    (score, score as f32 - 10.0 * f32::from(extra))
                });
                let total = [self.scores[side] + us.0, self.scores[1 - side] + them.0];
                let mut worth = us.1 - them.1;
                if total[0].max(total[1]) >= self.target {
                    worth += if total[0] > total[1] { 150.0 } else { -150.0 };
                }
                worth
            }
        }
    }

    /// The card to play. It has to be this seat's turn.
    pub fn card(&self, level: Level) -> Card {
        if level == Level::Easy {
            return simple::casual_card(&self.round);
        }
        let options = self.choices();
        if options.len() == 1 {
            return options[0];
        }
        let mut rng = self.rng();
        let mut worth = vec![0.0; options.len()];
        for _ in 0..level.deals() {
            let deal = self.imagine(&mut rng);
            for (&c, w) in options.iter().zip(&mut worth) {
                let mut r = deal;
                r.play(c);
                *w += self.worth(&finish(r));
            }
        }
        options[best(&worth)]
    }

    /// The legal cards, less any that are as good as another: two in a row,
    /// counting only cards still to be played.
    fn choices(&self) -> Vec<Card> {
        let r = &self.round;
        let legal = r.legal();
        // The cards in this trick are still in the way of each other.
        let between = ALL & !self.hand() & !r.gone() | set(r.trick.played());
        let mut out: Vec<Card> = Vec::with_capacity(13);
        for c in cards(legal) {
            let twin = out.last().is_some_and(|&d| {
                suit(d) == suit(c)
                    && between & above(d) & below(c) == 0
                    && (r.kind == Kind::Spades || ![c, d].contains(&QUEEN_OF_SPADES))
            });
            match (twin, r.kind) {
                (false, _) => out.push(c),
                // Of equals, keep the lower in Spades, and lose the higher in Hearts.
                (true, Kind::Hearts) => *out.last_mut().unwrap() = c,
                (true, Kind::Spades) => {}
            }
        }
        out
    }

    /// The three cards to pass in Hearts, `to` seats to the left.
    pub fn pass(&self, level: Level, to: usize) -> Set {
        let hand = self.hand();
        if level == Level::Easy {
            return simple::pass(hand);
        }
        let mut order: Vec<Card> = cards(hand).collect();
        order.sort_by_key(|&c| (-simple::unwanted(hand, c), c));
        let mut options = Vec::new();
        for a in 0..7 {
            for b in a + 1..7 {
                options.extend((b + 1..7).map(|c| set(&[order[a], order[b], order[c]])));
            }
        }
        let mut rng = self.rng();
        let mut worth = vec![0.0; options.len()];
        for _ in 0..PASS_DEALS {
            let deal = self.deal(&mut rng);
            let theirs = deal.hands.map(simple::pass);
            for (&mine, w) in options.iter().zip(&mut worth) {
                let mut gave = theirs;
                gave[self.seat] = mine;
                *w += self.worth(&finish(exchange(deal.hands, gave, to)));
            }
        }
        options[best(&worth)]
    }

    /// The bid in Spades.
    pub fn bid(&self, level: Level) -> u8 {
        if level == Level::Easy {
            return simple::bid(self.hand());
        }
        let partner = (self.seat + 2) % 4;
        let mut rng = self.rng();
        let (mut took, mut held) = (0, 0);
        for _ in 0..BID_DEALS {
            let deal = self.imagine(&mut rng);
            let mut open = deal;
            // Everyone out for all they can get.
            open.bids = [13; 4];
            took += u32::from(finish(open).tricks[self.seat]);
            let mut nil = deal;
            nil.bids = [5; 4];
            nil.bids[self.seat] = NIL;
            nil.bids[partner] = if self.round.bids[partner] == NO_BID { 4 } else { self.round.bids[partner] };
            held += u32::from(finish(nil).tricks[self.seat] == 0);
        }
        let deals = BID_DEALS as f32;
        let expected = (took as f32 / deals + simple::strength(self.hand())) / 2.0;
        // Missing a bid costs more than an extra trick does.
        let (short, margin) = level.caution();
        let bid = ((expected - short).round() as u8).clamp(1, 13);
        let nil = 200.0 * held as f32 / deals - 100.0;
        if nil > 10.0 * f32::from(bid) + margin && self.round.bids[partner] != NIL { NIL } else { bid }
    }
}

fn best(worth: &[f32]) -> usize {
    (0..worth.len()).max_by(|&a, &b| worth[a].total_cmp(&worth[b])).unwrap()
}

/// Let the simple players play the hand to its end.
fn finish(mut r: Round) -> Round {
    while !r.done() {
        r.play(simple::card(&r));
    }
    r
}

/// A hand of Hearts after everyone has passed.
pub fn exchange(mut hands: [Set; 4], gave: [Set; 4], to: usize) -> Round {
    for s in 0..4 {
        hands[s] &= !gave[s];
    }
    for s in 0..4 {
        hands[(s + to) % 4] |= gave[s];
    }
    let leader = hands.iter().position(|h| h & only(TWO_OF_CLUBS) != 0).unwrap();
    Round::new(Kind::Hearts, hands, leader)
}

/// Fit in a card when everyone who could have it is full: someone gives up a
/// card that another player with room could have. That can take two steps.
fn make_room(c: Card, dealt: &mut [Set; 4], room: &mut [usize; 4], could: &impl Fn(usize, Card) -> bool) {
    let moved = |from: usize, to: usize, dealt: &[Set; 4]| cards(dealt[from]).find(|&d| to != from && could(to, d));
    for a in (0..4).filter(|&s| could(s, c)) {
        for b in 0..4 {
            let Some(d) = moved(a, b, dealt) else { continue };
            let give = |from: usize, to: usize, d: Card, dealt: &mut [Set; 4]| {
                dealt[from] &= !only(d);
                dealt[to] |= only(d);
            };
            if room[b] > 0 {
                give(a, b, d, dealt);
                dealt[a] |= only(c);
                room[b] -= 1;
                return;
            }
            for e in 0..4 {
                if room[e] == 0 || e == a {
                    continue;
                }
                if let Some(f) = moved(b, e, dealt) {
                    give(b, e, f, dealt);
                    give(a, b, d, dealt);
                    dealt[a] |= only(c);
                    room[e] -= 1;
                    return;
                }
            }
        }
    }
    unreachable!("the real deal fits, so some deal does");
}
