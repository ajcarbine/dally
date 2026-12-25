//! Looks for a way to win Klondike, FreeCell, and Yukon, seeing every card. It's a best-first search with a
//! limit, so finding nothing doesn't prove there's nothing to find.

use crate::columns::Columns;
use crate::table::{is_red, rank, stacks, suit, Card, Kind, Move, CELLS, FOUNDATIONS, WASTE};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

struct Node {
    table: Columns,
    parent: u32,
    draws: u8,
    last: Move,
}

/// The moves that win from here, looking at no more than `limit` positions.
pub fn solve(start: &Columns, limit: usize) -> Option<Vec<Move>> {
    if start.won() {
        return Some(Vec::new());
    }
    let mut nodes = vec![Node { table: *start, parent: 0, draws: 0, last: Move::DRAW }];
    let mut seen = HashSet::from([key(start)]);
    let mut queue = BinaryHeap::from([(Reverse(0), 0u32, 0u32)]);
    let mut steps = Vec::new();
    while let Some((_, at, depth)) = queue.pop() {
        let table = nodes[at as usize].table;
        steps.clear();
        options(&table, &mut steps);
        for &(draws, last) in &steps {
            let mut next = table;
            for _ in 0..draws {
                next.play(Move::DRAW);
            }
            if !next.play(last) || !seen.insert(key(&next)) {
                continue;
            }
            nodes.push(Node { table: next, parent: at, draws, last });
            let id = nodes.len() as u32 - 1;
            if next.won() {
                return Some(trace(&nodes, id));
            }
            if nodes.len() >= limit {
                return None;
            }
            // Prefer shorter ways to win, and fewer trips through the stock.
            queue.push((Reverse(cost(&next) + depth as i32 + 1 + draws as i32 / 4), id, depth + 1));
        }
    }
    None
}

fn trace(nodes: &[Node], mut at: u32) -> Vec<Move> {
    let mut out = Vec::new();
    while at != 0 {
        let n = &nodes[at as usize];
        out.push(n.last);
        out.extend((0..n.draws).map(|_| Move::DRAW));
        at = n.parent;
    }
    out.reverse();
    out
}

pub(crate) fn mix(x: u64) -> u64 {
    let x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The same for positions that differ only in the order of columns or cells.
fn key(t: &Columns) -> u64 {
    let hash = |cards: &[Card], seed: u64| cards.iter().fold(mix(seed), |h, &c| mix(h ^ (c as u64 + 1)));
    let cols = t.cols.iter().fold(0u64, |h, c| h.wrapping_add(hash(c.cards(), 100 + c.down as u64)));
    let cells = t.cells.iter().flatten().fold(0u64, |h, &c| h.wrapping_add(mix(1000 + c as u64)));
    // Drawing one at a time, every card left can be reached from anywhere.
    let waste = if t.kind == Kind::KlondikeThree { t.waste } else { 0 };
    mix(cols ^ mix(cells)) ^ hash(t.talon(), 200 + waste as u64)
}

/// Putting this card up can't hurt: nothing that could sit on it still needs to.
fn safe(t: &Columns, c: Card) -> bool {
    let other = if is_red(c) { [0, 2] } else { [1, 3] };
    rank(c) <= 2 || other.iter().all(|&s| t.up[s] + 1 >= rank(c))
}

/// Moves worth trying, each after some number of draws.
fn options(t: &Columns, out: &mut Vec<(u8, Move)>) {
    let up = |from: usize, c: Card| Move::new(from, FOUNDATIONS + suit(c), 1);
    for from in 0..FOUNDATIONS {
        if let Some(c) = t.lift(from, 1) {
            let m = up(from, c);
            if t.legal(m) {
                if safe(t, c) {
                    out.clear();
                    out.push((0, m));
                    return;
                }
                out.push((0, m));
            }
        }
    }

    let freecell = t.kind == Kind::FreeCell;
    let columns = t.kind.columns();
    let empty = (0..columns).find(|&i| t.cols[i].cards().is_empty());
    // Empty columns are all alike, so only the first is worth considering.
    let target = |to: usize| !t.cols[to].cards().is_empty() || Some(to) == empty;

    for from in 0..columns {
        let cards = t.cols[from].cards();
        for count in 1..=t.grip(from) {
            let whole = count == cards.len();
            // Outside FreeCell, splitting a run is only useful to put up the card it uncovers.
            if !freecell && count < t.grip(from) {
                let first = cards.len() - count;
                let c = cards[first - 1];
                if stacks(cards[first], c) && t.up[suit(c)] + 1 != rank(c) {
                    continue;
                }
            }
            for to in (0..columns).filter(|&to| target(to) && !(whole && Some(to) == empty)) {
                let m = Move::new(from, to, count);
                if t.legal(m) {
                    out.push((0, m));
                }
            }
        }
    }

    if freecell {
        for cell in CELLS..FOUNDATIONS {
            for to in (0..columns).filter(|&to| target(to)) {
                let m = Move::new(cell, to, 1);
                if t.legal(m) {
                    out.push((0, m));
                }
            }
        }
        if let Some(free) = t.cells.iter().position(|c| c.is_none()) {
            out.extend((0..columns).filter(|&i| t.cols[i].run() > 0).map(|i| (0, Move::new(i, CELLS + free, 1))));
        }
        return;
    }

    for (draws, waste) in t.passes() {
        let drawn = t.drawn_to(waste);
        let Some(c) = drawn.lift(WASTE, 1) else { continue };
        for to in (0..columns).filter(|&to| target(to)).chain([FOUNDATIONS + suit(c)]) {
            let m = Move::new(WASTE, to, 1);
            if drawn.legal(m) {
                out.push((draws, m));
            }
        }
    }
}

/// Roughly how far a position is from won. Lower is better.
fn cost(t: &Columns) -> i32 {
    let left = 52 - t.up.iter().map(|&n| n as i32).sum::<i32>();
    let mut cost = left * 4;
    for col in &t.cols {
        let cards = col.cards();
        cost += col.down as i32 * 10;
        // A card above a lower one of its suit has to move before that one can go up.
        for (i, &c) in cards.iter().enumerate() {
            let buries = cards[..i].iter().any(|&b| suit(b) == suit(c) && rank(b) < rank(c));
            cost += 3 * buries as i32;
        }
        if t.kind == Kind::FreeCell {
            // Cards sitting on the next one needed.
            if let Some(i) = cards.iter().position(|&c| t.up[suit(c)] + 1 == rank(c)) {
                cost += 4 * (cards.len() - 1 - i) as i32;
            }
            cost += 2 * cards.windows(2).filter(|w| !stacks(w[1], w[0])).count() as i32;
            cost -= 4 * cards.is_empty() as i32;
        }
    }
    cost + 3 * t.cells.iter().flatten().count() as i32 + 2 * t.talon().len() as i32
}
