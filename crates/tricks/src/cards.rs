//! Cards, and sets of them as bits, so that a hand is one number.

/// 0–51: suit × 13 + rank, suits in the order ♠ ♥ ♣ ♦. Aces are high here, so
/// rank 0 is the two and 12 the ace, and a stronger card is a higher number.
pub type Card = u8;
pub type Set = u64;

pub const SPADES: usize = 0;
pub const HEARTS: usize = 1;
pub const CLUBS: usize = 2;
pub const DIAMONDS: usize = 3;

pub const ALL: Set = (1 << 52) - 1;
pub const QUEEN_OF_SPADES: Card = 10;
pub const TWO_OF_CLUBS: Card = 26;

pub const fn suit(c: Card) -> usize {
    c as usize / 13
}
/// 0 (two) to 12 (ace).
pub const fn rank(c: Card) -> u8 {
    c % 13
}
pub const fn only(c: Card) -> Set {
    1 << c
}
/// Every card of a suit.
pub const fn all_of(suit: usize) -> Set {
    0x1fff << (13 * suit)
}
/// The cards numbered lower than `c`. Within its suit, those are the weaker ones.
pub const fn below(c: Card) -> Set {
    (1 << c) - 1
}
pub const fn above(c: Card) -> Set {
    ALL & !below(c) & !only(c)
}
/// The highest-numbered card of a set that isn't empty.
pub const fn highest(set: Set) -> Card {
    63 - set.leading_zeros() as Card
}
pub const fn lowest(set: Set) -> Card {
    set.trailing_zeros() as Card
}

pub fn cards(mut set: Set) -> impl Iterator<Item = Card> {
    std::iter::from_fn(move || {
        (set != 0).then(|| {
            let c = lowest(set);
            set &= set - 1;
            c
        })
    })
}

pub fn set(cards: &[Card]) -> Set {
    cards.iter().fold(0, |s, &c| s | only(c))
}
