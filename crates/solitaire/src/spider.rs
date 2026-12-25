//! Spider: two decks in ten columns. Cards go on any card one higher, but only
//! move together in one suit. A run from king to ace in one suit leaves the
//! table, and clearing them all wins.

use crate::solver::mix;
use crate::table::{rank, Card, Kind, Move, FOUNDATIONS, STOCK};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

const COLUMNS: usize = 10;
const CARDS: usize = 104;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spider {
    pub(crate) kind: Kind,
    /// Each column in turn, then the stock with the next card to deal first,
    /// then the finished runs with the latest first.
    cards: [Card; CARDS],
    len: [u8; COLUMNS],
    /// How many in each column, from the top, are still face down.
    down: [u8; COLUMNS],
    stock: u8,
}

impl Spider {
    pub fn deal(kind: Kind, deck: &[Card]) -> Self {
        let mut t = Spider {
            kind,
            cards: deck.try_into().expect("two decks"),
            len: std::array::from_fn(|i| if i < 4 { 6 } else { 5 }),
            down: [0; COLUMNS],
            stock: 50,
        };
        t.down = t.len.map(|n| n - 1);
        t
    }

    fn suit(&self, c: Card) -> usize {
        // The same as the remainder, since there are one, two, or four.
        c as usize / 13 & (self.kind.suits() - 1)
    }
    /// Whether `c` can sit on `on` and move along with it.
    fn joins(&self, c: Card, on: Card) -> bool {
        rank(c) + 1 == rank(on) && self.suit(c) == self.suit(on)
    }

    fn start(&self, col: usize) -> usize {
        self.len[..col].iter().map(|&n| n as usize).sum()
    }
    fn column(&self, col: usize) -> &[Card] {
        &self.cards[self.start(col)..][..self.len[col] as usize]
    }
    /// Cards that haven't left the table: in the columns, then with the stock too.
    fn in_columns(&self) -> usize {
        self.start(COLUMNS)
    }
    fn in_play(&self) -> usize {
        self.in_columns() + self.stock as usize
    }

    pub fn won(&self) -> bool {
        self.in_play() == 0
    }

    /// How many cards at the end of a column can move together.
    fn run(&self, col: usize) -> usize {
        let up = &self.column(col)[self.down[col] as usize..];
        if up.is_empty() {
            return 0;
        }
        1 + up.windows(2).rev().take_while(|w| self.joins(w[1], w[0])).count()
    }

    pub fn legal(&self, m: Move) -> bool {
        if m == Move::DRAW {
            // Every column needs a card first, unless there aren't enough to go round.
            return self.stock > 0 && (!self.len.contains(&0) || self.in_columns() < COLUMNS);
        }
        let (from, to, count) = (m.from as usize, m.to as usize, m.count as usize);
        if from == to || from >= COLUMNS || to >= COLUMNS || !(1..=self.run(from)).contains(&count) {
            return false;
        }
        let cards = self.column(from);
        self.column(to).last().is_none_or(|&on| rank(cards[cards.len() - count]) + 1 == rank(on))
    }

    /// Make a move if the rules allow it.
    pub fn play(&mut self, m: Move) -> bool {
        if !self.legal(m) {
            return false;
        }
        if m == Move::DRAW {
            let dealt: [Card; COLUMNS] = self.cards[self.in_columns()..][..COLUMNS].try_into().unwrap();
            // From the last column back, make room for one more card on each.
            let mut end = self.in_columns();
            for col in (0..COLUMNS).rev() {
                let start = end - self.len[col] as usize;
                self.cards.copy_within(start..end, start + col);
                self.cards[end + col] = dealt[col];
                self.len[col] += 1;
                end = start;
            }
            self.stock -= COLUMNS as u8;
            (0..COLUMNS).for_each(|col| self.settle(col));
            return true;
        }
        let (from, to, count) = (m.from as usize, m.to as usize, m.count as usize);
        let (a, b) = (self.start(from + 1), self.start(to + 1));
        if from < to {
            self.cards[a - count..b].rotate_left(count);
        } else {
            self.cards[b..a].rotate_right(count);
        }
        self.len[from] -= m.count;
        self.len[to] += m.count;
        self.turn_up(from);
        self.settle(to);
        true
    }

    fn turn_up(&mut self, col: usize) {
        self.down[col] = self.down[col].min(self.len[col].saturating_sub(1));
    }

    /// Take away a finished run from the end of a column.
    fn settle(&mut self, col: usize) {
        if self.run(col) == 13 {
            let end = self.start(col + 1);
            let rest = self.in_play();
            self.cards[end - 13..rest].rotate_left(13);
            self.len[col] -= 13;
            self.turn_up(col);
        }
    }

    /// Everywhere the last `count` cards of a place can go.
    pub fn targets(&self, from: usize, count: usize) -> Vec<usize> {
        (0..COLUMNS).filter(|&to| self.legal(Move::new(from, to, count))).collect()
    }

    /// Where a tapped card should go: onto its own suit, where that makes the
    /// longest run, else onto another card, else an empty column.
    pub fn best(&self, from: usize, count: usize) -> Option<usize> {
        let first = *self.column(from.min(COLUMNS - 1)).iter().nth_back(count.checked_sub(1)?)?;
        self.targets(from, count)
            .into_iter()
            .filter(|&to| self.len[to] > 0 || self.len[from] as usize > count)
            .min_by_key(|&to| match self.column(to).last() {
                Some(&on) if self.joins(first, on) => -(self.run(to) as i32),
                Some(_) => 1,
                None => 2,
            })
    }

    /// No card can go anywhere, and there are none left to deal.
    pub fn stuck(&self) -> bool {
        !self.won()
            && self.stock == 0
            && !(0..COLUMNS).any(|from| (1..=self.run(from)).any(|count| self.best(from, count).is_some()))
    }

    /// Whether any card in the columns is face down.
    pub fn hidden(&self) -> bool {
        self.down.iter().any(|&n| n > 0)
    }

    /// Where each of the 104 cards is: place, position within it, face up.
    pub fn layout(&self) -> Vec<(u8, u8, bool)> {
        let mut out = vec![(0, 0, true); CARDS];
        for col in 0..COLUMNS {
            for (i, &c) in self.column(col).iter().enumerate() {
                out[c as usize] = (col as u8, i as u8, i >= self.down[col] as usize);
            }
        }
        for (i, &c) in self.cards[self.in_columns()..self.in_play()].iter().enumerate() {
            // The next card to deal is on top.
            out[c as usize] = (STOCK as u8, self.stock - 1 - i as u8, false);
        }
        for (i, &c) in self.cards[self.in_play()..].iter().rev().enumerate() {
            // Finished runs, the first at the bottom, each with its king on top.
            out[c as usize] = (FOUNDATIONS as u8, i as u8, true);
        }
        out
    }

    /// Every way to move all that can go together from the end of one column to
    /// another, other than a whole column to an empty one.
    fn shifts(&self) -> impl Iterator<Item = Move> + use<'_> {
        (0..COLUMNS).flat_map(move |from| {
            let (cards, count) = (self.column(from), self.run(from));
            let first = cards.len().checked_sub(count.max(1)).map(|i| cards[i]);
            let fits = move |to: usize| match self.column(to).last() {
                Some(&on) => first.is_some_and(|c| rank(c) + 1 == rank(on)),
                None => cards.len() > count,
            };
            (0..COLUMNS).filter(move |&to| fits(to)).map(move |to| Move::new(from, to, count))
        })
    }

    /// Moving everything that can go together from one column onto the same suit in another.
    fn joining_move(&self) -> Option<Move> {
        self.shifts().find(|m| {
            let from = self.column(m.from as usize);
            self.column(m.to as usize).last().is_some_and(|&on| self.joins(from[from.len() - m.count as usize], on))
        })
    }

    /// The next move if the game can be won just by putting suits together,
    /// moving at most one thing out of the way each time.
    pub fn finishing_move(&self) -> Option<Move> {
        if self.stock > 0 {
            return None;
        }
        let mut t = *self;
        let mut first = None;
        // Each time round leaves one less thing to move, so this ends.
        while !t.won() {
            let clearing = || {
                t.shifts().find(|&m| {
                    let mut next = t;
                    next.play(m) && next.joining_move().is_some()
                })
            };
            let m = t.joining_move().or_else(clearing)?;
            t.play(m);
            first.get_or_insert(m);
        }
        first
    }

    /// Moves worth trying.
    fn options(&self, out: &mut Vec<Move>) {
        // The last card in each column, and how many go with it.
        let ends: [Option<Card>; COLUMNS] = std::array::from_fn(|col| self.column(col).last().copied());
        let runs: [usize; COLUMNS] = std::array::from_fn(|col| self.run(col));
        // Empty columns are all alike, so only the first is worth considering.
        let empty = ends.iter().position(Option::is_none);
        for from in 0..COLUMNS {
            let (Some(end), run) = (ends[from], runs[from]) else { continue };
            for to in 0..COLUMNS {
                let Some(on) = ends[to] else { continue };
                // How many cards have to move for the first to fit.
                let count = (rank(on) as usize).saturating_sub(rank(end) as usize);
                // Splitting a run is only useful to make a longer one.
                let longer = || self.suit(end) == self.suit(on) && runs[to] + count > run;
                if count == run || ((1..run).contains(&count) && longer()) {
                    out.push(Move::new(from, to, count));
                }
            }
            let Some(to) = empty else { continue };
            if self.len[from] as usize > run {
                out.push(Move::new(from, to, run));
            }
            // Every column has to be filled before dealing, which can mean splitting a run.
            if self.stock > 0 && run > 1 {
                out.push(Move::new(from, to, 1));
            }
        }
        if self.legal(Move::DRAW) {
            out.push(Move::DRAW);
        }
    }

    /// What the solver needs to know about a column: a hash of its cards, and
    /// roughly how far it is from won. Lower is better. The numbers are the ones
    /// that won the most deals with four suits, out of many tried.
    fn study(&self, col: usize) -> (u64, i32) {
        let cards = self.column(col);
        let down = self.down[col] as usize;
        let hash = |h: u64, &c: &Card| (h ^ (self.suit(c) as u64 * 13 + rank(c) as u64)).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23);
        let key = mix(cards.iter().fold(100 + down as u64, hash));
        let Some(&first) = cards.first() else { return (key, -6) };
        // Only a column that starts with a king can stay where it is.
        let mut cost = 20 * down as i32 + 6 * (down > 0 || rank(first) != 13) as i32;
        for pair in cards[down..].windows(2) {
            cost += if self.joins(pair[1], pair[0]) {
                0
            } else if rank(pair[1]) + 1 == rank(pair[0]) {
                23
            } else {
                14
            };
        }
        (key, cost)
    }

    /// The moves that win from here, looking at no more than `limit` positions.
    ///
    /// It's a best-first search, like the one for the other column games. But a
    /// deal makes any position look worse, so the search would put dealing off
    /// for as long as it could. Instead, positions are only compared with those
    /// that have as much left in the stock, and each amount gets a turn.
    pub(crate) fn solve(&self, limit: usize) -> Option<Vec<Move>> {
        const TURN: usize = 320;
        if self.won() {
            return Some(Vec::new());
        }
        let start = Node { table: *self, columns: std::array::from_fn(|col| self.study(col)), before: 0, step: Move::DRAW };
        let mut seen: HashSet<u64, BuildHasherDefault<Mixed>> = HashSet::default();
        seen.insert(start.key());
        let mut nodes = vec![start];
        let mut queues = vec![BinaryHeap::new(); self.stock as usize / COLUMNS + 1];
        queues.last_mut()?.push((Reverse(0), 0, 0));
        let mut steps = Vec::new();
        while queues.iter().any(|q| !q.is_empty()) {
            for deals in (0..queues.len()).rev() {
                for _ in 0..TURN {
                    let Some((_, at, depth)) = queues[deals].pop() else { break };
                    steps.clear();
                    nodes[at as usize].table.options(&mut steps);
                    for &m in &steps {
                        let next = nodes[at as usize].after(m, at);
                        if !seen.insert(next.key()) {
                            continue;
                        }
                        let id = nodes.len() as u32;
                        // Prefer shorter ways to win.
                        let cost = next.cost() + 3 * depth;
                        let (left, won) = (next.table.stock as usize / COLUMNS, next.table.won());
                        nodes.push(next);
                        if won {
                            let back = std::iter::successors(Some(id), |&at| Some(nodes[at as usize].before)).take_while(|&at| at != 0);
                            let mut moves: Vec<Move> = back.map(|at| nodes[at as usize].step).collect();
                            moves.reverse();
                            return Some(moves);
                        }
                        if nodes.len() >= limit {
                            return None;
                        }
                        queues[left].push((Reverse(cost), id, depth + 1));
                    }
                }
            }
        }
        None
    }
}

/// A position the solver has reached.
struct Node {
    table: Spider,
    /// What `study` says about each column, kept because most moves only change two.
    columns: [(u64, i32); COLUMNS],
    /// The position before it, and the move between them.
    before: u32,
    step: Move,
}

impl Node {
    /// `m` has to be legal, and `at` is where this position is.
    fn after(&self, m: Move, at: u32) -> Node {
        let mut next = Node { before: at, step: m, ..*self };
        next.table.play(m);
        let mut study = |col: usize| next.columns[col] = next.table.study(col);
        if m == Move::DRAW {
            (0..COLUMNS).for_each(study);
        } else {
            study(m.from as usize);
            study(m.to as usize);
        }
        next
    }

    /// The same for positions that differ only in the order of columns. That
    /// matters to the next deal, but too little to look at each one.
    fn key(&self) -> u64 {
        mix(self.columns.iter().fold(self.table.stock as u64, |all, c| all.wrapping_add(c.0)))
    }

    fn cost(&self) -> i32 {
        let finished = (CARDS - self.table.in_play()) / 13;
        self.columns.iter().map(|c| c.1).sum::<i32>() - 25 * finished as i32
    }
}

/// Keys are mixed already, so they don't need hashing again.
#[derive(Default)]
struct Mixed(u64);

impl Hasher for Mixed {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write_u64(&mut self, key: u64) {
        self.0 = key;
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only for keys");
    }
}
