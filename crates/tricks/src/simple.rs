//! Players that follow a few fixed rules. They're quick, so the computer
//! players use them to play out the deals they imagine, and the tests use them
//! as opponents to beat. Easy players are these, without the card counting.
//! They look only at their own hand and what's been played.

use crate::cards::*;
use crate::round::{Kind, NIL, NO_BID, Round, beats};

/// The card for the seat whose turn it is.
pub fn card(r: &Round) -> Card {
    follow_rules(r, r.gone())
}

/// The same, from someone who doesn't count cards. All they remember is the
/// trick on the table, and whether the queen of spades has been played.
pub fn casual_card(r: &Round) -> Card {
    follow_rules(r, set(r.trick.played()) | r.gone() & only(QUEEN_OF_SPADES))
}

/// `gone` is the cards the player remembers being played.
fn follow_rules(r: &Round, gone: Set) -> Card {
    let legal = r.legal();
    if legal & (legal - 1) == 0 {
        return lowest(legal);
    }
    match r.kind {
        Kind::Hearts => hearts(r, legal, gone),
        Kind::Spades => spades(r, legal, gone),
    }
}

/// The highest rank in a set of mixed suits.
fn top_rank(set: Set) -> Card {
    cards(set).max_by_key(|&c| rank(c)).unwrap()
}
fn bottom_rank(set: Set) -> Card {
    cards(set).min_by_key(|&c| rank(c)).unwrap()
}

/* ---------- Hearts ---------- */
const BIG_SPADES: Set = only(QUEEN_OF_SPADES + 1) | only(QUEEN_OF_SPADES + 2);

fn hearts(r: &Round, legal: Set, gone: Set) -> Card {
    let seat = r.turn();
    let hand = r.hands[seat];
    let unseen = ALL & !hand & !gone;
    let queen_out = unseen & only(QUEEN_OF_SPADES) != 0;
    let queen = only(QUEEN_OF_SPADES);

    if r.trick.len == 0 {
        // Draw the queen out, or else lead what's most likely to lose.
        let small = legal & all_of(SPADES) & below(QUEEN_OF_SPADES);
        if queen_out && hand & BIG_SPADES == 0 && small != 0 {
            return highest(small);
        }
        let lead = |s: usize| {
            let mine = legal & all_of(s) & !queen;
            (mine != 0).then(|| {
                let c = lowest(mine);
                let over = (unseen & all_of(s) & above(c)).count_ones() as i32;
                let under = (unseen & all_of(s) & below(c)).count_ones() as i32;
                let bad = if s == SPADES && queen_out { 4 } else { 0 };
                (if over == 0 { -20 } else { over - 2 * under - bad }, c)
            })
        };
        return (0..4).filter_map(lead).max().map_or(lowest(legal), |(_, c)| c);
    }

    let (_, best) = r.trick.best(r.kind);
    if legal & all_of(r.trick.suit()) == 0 {
        // Can't follow: get rid of whatever is most dangerous.
        if legal & queen != 0 {
            return QUEEN_OF_SPADES;
        }
        if queen_out && legal & BIG_SPADES != 0 {
            return highest(legal & BIG_SPADES);
        }
        let red = legal & all_of(HEARTS);
        return if red != 0 { highest(red) } else { top_rank(legal) };
    }

    let under = legal & below(best);
    if under & queen != 0 {
        return QUEEN_OF_SPADES;
    }
    let last = r.trick.len == 3;
    if last && r.trick.points() == 0 && legal & !queen != 0 {
        return highest(legal & !queen);
    }
    if under != 0 {
        return highest(under);
    }
    // Bound to go over, though someone may still go higher.
    let over = if legal & !queen != 0 { legal & !queen } else { legal };
    if last { highest(over) } else { lowest(over) }
}

/// How much a card is worth passing on. Higher goes first.
pub fn unwanted(hand: Set, c: Card) -> i32 {
    let s = suit(c);
    let held = (hand & all_of(s)).count_ones() as i32;
    let r = i32::from(rank(c));
    match s {
        // Enough small spades keep the big ones safe.
        SPADES if c >= QUEEN_OF_SPADES => if held >= 5 { 2 } else { 40 - (c != QUEEN_OF_SPADES) as i32 },
        SPADES => -10,
        HEARTS => r * 2 + 2,
        _ => r * 2 - held * 2 + if held <= 2 { 6 } else { 0 },
    }
}

/// The three cards to pass.
pub fn pass(hand: Set) -> Set {
    let mut order: Vec<Card> = cards(hand).collect();
    order.sort_by_key(|&c| (-unwanted(hand, c), c));
    set(&order[..3])
}

/* ---------- Spades ---------- */
/// About how many tricks a hand should take.
pub fn strength(hand: Set) -> f32 {
    let trumps = (hand & all_of(SPADES)).count_ones();
    let mut sum = trumps.saturating_sub(3) as f32;
    for s in 0..4 {
        let held = hand & all_of(s);
        let n = held.count_ones();
        let has = |r: u8| held & only((s * 13) as Card + r) != 0;
        if s == SPADES {
            let small = |need: u32, worth: f32| if n >= need { worth } else { worth / 3.0 };
            sum += has(12) as u8 as f32 + if has(11) { small(2, 0.95) } else { 0.0 } + if has(10) { small(3, 0.6) } else { 0.0 };
        } else {
            if has(12) { sum += if n > 6 { 0.6 } else { 0.95 } }
            if has(11) { sum += if (2..=5).contains(&n) { 0.65 } else { 0.25 } }
            if has(10) && (3..=4).contains(&n) { sum += 0.25 }
            // Short suits, to trump.
            if n < 2 && trumps > 1 { sum += if n == 0 { 0.9 } else { 0.4 } }
        }
    }
    sum
}

pub fn bid(hand: Set) -> u8 {
    (strength(hand).round() as u8).clamp(1, 13)
}

/// Still on course for nil.
fn nil(r: &Round, seat: usize) -> bool {
    r.bids[seat] == NIL && r.tricks[seat] == 0
}

fn spades(r: &Round, legal: Set, gone: Set) -> Card {
    let seat = r.turn();
    let partner = (seat + 2) % 4;
    let trumps = all_of(SPADES);
    let hand = r.hands[seat];
    let unseen = ALL & !hand & !gone;
    let boss = |c: Card| unseen & all_of(suit(c)) & above(c) == 0;

    let (bid, took) = r.contract(seat % 2);
    let (their_bid, their_took) = r.contract(1 - seat % 2);
    let left = 13 - r.tricks.iter().sum::<u8>();
    // Extra tricks only cost, unless they'd set the other side.
    let setting = their_bid != NO_BID && their_took < their_bid && their_bid - their_took + 1 >= left;
    let want = took < bid || setting || r.bids[(seat + 1) % 4] == NO_BID;
    let covering = nil(r, partner);
    let ducking = nil(r, seat) || (!want && !covering);
    let hunting = |s: usize| s % 2 != seat % 2 && nil(r, s);

    if r.trick.len == 0 {
        if ducking {
            return bottom_rank(legal);
        }
        if !covering && (hunting((seat + 1) % 4) || hunting((seat + 3) % 4)) {
            return bottom_rank(legal);
        }
        let sure = cards(legal & !trumps).find(|&c| boss(c));
        if let Some(c) = sure {
            return c;
        }
        if covering {
            return top_rank(legal);
        }
        let trump = legal & trumps;
        if trump != 0 && boss(highest(trump)) && trump.count_ones() > 3 {
            return highest(trump);
        }
        let side = legal & !trumps;
        return if side != 0 { bottom_rank(side) } else { lowest(legal) };
    }

    let (winner, best) = r.trick.best(r.kind);
    let over = cards(legal).filter(|&c| beats(r.kind, c, best)).fold(0, |s, c| s | only(c));
    let under = legal & !over;
    let last = r.trick.len == 3;
    let following = legal & all_of(r.trick.suit()) != 0;

    if ducking {
        if under == 0 {
            return if last && !nil(r, seat) { highest(over) } else { lowest(over) };
        }
        // Can't win with a spade that's under someone else's, so lose those first.
        let spade = under & trumps;
        return if following { highest(under) } else if spade != 0 { highest(spade) } else { top_rank(under) };
    }

    if hunting(winner) && under != 0 {
        // Leave them the trick they said they wouldn't take.
        return if following { highest(under) } else { top_rank(under) };
    }

    let rescue = covering && winner == partner;
    let ours = winner == partner && !rescue;
    if over != 0 && !(ours && (last || boss(best) || !following)) {
        if !following {
            return lowest(over); // trump, as cheaply as we can
        }
        let top = highest(over);
        if last {
            return lowest(over);
        }
        if boss(top) || r.trick.len == 2 || rescue {
            return if ours && !boss(top) { lowest(legal) } else { top };
        }
    }
    let side = legal & !trumps;
    if following { lowest(legal) } else if side != 0 { bottom_rank(side) } else { lowest(legal) }
}
