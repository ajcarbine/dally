//! Playable game state: where the blocks are, unlimited undo and redo, and hints. The number of
//! moves belongs to the position, so undo takes them back too.

use crate::board::{Kind, Layout, Slides, GOAL, OUT};
use crate::level::Level;
use crate::search::{way_out, EMPTY};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;
const NONE: u8 = u8::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Position {
    /// The top left of each block.
    places: Vec<u8>,
    moves: u32,
    /// The block that the last move slid, or `NONE`. Sliding it again is part of the same move.
    last: u8,
}

#[derive(Clone, Debug)]
pub struct Game {
    level: Level,
    fewest: usize,
    kinds: Vec<Kind>,
    start: Vec<u8>,
    now: Position,
    undo: Vec<Position>,
    redo: Vec<Position>,
}

impl Game {
    pub fn new(level: Level, seed: u64) -> Self {
        let (layout, fewest) = level.board(&mut Rng::new(seed));
        let (kinds, start): (Vec<_>, Vec<_>) = layout.blocks().map(|(kind, at)| (kind, at as u8)).unzip();
        let now = Position { places: start.clone(), moves: 0, last: NONE };
        Game { level, fewest, kinds, start, now, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn level(&self) -> Level {
        self.level
    }
    /// The fewest moves that solve it from the start, going out included.
    pub fn fewest(&self) -> usize {
        self.fewest
    }
    pub fn moves(&self) -> u32 {
        self.now.moves
    }
    /// They keep their order for the whole game, so a block is named by where it is in this.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }
    pub fn places(&self) -> &[u8] {
        &self.now.places
    }
    /// Once the large block is out, this still has it at the opening.
    pub fn layout(&self) -> Layout {
        layout(&self.kinds, &self.now.places).expect("blocks never overlap")
    }
    /// Whether the large block is out. Getting it to the opening isn't enough.
    pub fn solved(&self) -> bool {
        self.now.places[self.large()] as usize == OUT
    }
    fn large(&self) -> usize {
        self.kinds.iter().position(|&k| k == Kind::Large).expect("there's always one")
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Everywhere a block can go in one move, starting with where it is.
    pub fn slides(&self, block: usize) -> Option<Slides> {
        let kind = *self.kinds.get(block)?;
        Some(match self.now.places[block] as usize {
            OUT if kind == Kind::Large => Slides::back_in(),
            at if kind == Kind::Large && self.layout().way_is_clear() => self.layout().slides(kind, at).with_out(),
            at => self.layout().slides(kind, at),
        })
    }

    /// Slide a block to any place it can get to. If it's the one that moved last, this carries on
    /// that move, and putting it back where that began takes the move away. Going out only carries
    /// on a move that began in line with the opening, so coming in from the side and then going out
    /// is two. Returns whether it moved.
    pub fn slide(&mut self, block: usize, to: usize) -> bool {
        if self.solved() || !self.slides(block).is_some_and(|s| s.ends().any(|end| end == to)) {
            return false;
        }
        let out = self.kinds[block] == Kind::Large && to == OUT;
        let straight = || self.undo.last().and_then(|p| layout(&self.kinds, &p.places)).is_some_and(Layout::way_is_clear);
        let same = self.now.last == block as u8 && (!out || straight());
        if !same {
            self.undo.push(self.now.clone());
            self.now.moves += 1;
            self.now.last = block as u8;
        }
        self.now.places[block] = to as u8;
        if let Some(before) = self.undo.pop_if(|before| same && before.places == self.now.places) {
            self.now = before;
        }
        self.redo.clear();
        true
    }

    /// Back to the start, with no moves made. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        if self.now.places == self.start && self.now.moves == 0 {
            return false;
        }
        let start = Position { places: self.start.clone(), moves: 0, last: NONE };
        self.undo.push(std::mem::replace(&mut self.now, start));
        self.redo.clear();
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.now, before));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.now, after));
        true
    }

    /// The next move on a shortest way out: a block, and where it goes. The last one is the
    /// large block going out. `None` once it's solved.
    pub fn hint(&self) -> Option<(usize, usize)> {
        if self.solved() {
            return None;
        }
        let way = way_out(self.layout())?;
        let Some(&next) = way.get(1) else { return Some((self.large(), OUT)) };
        (0..self.kinds.len()).find_map(|block| {
            let (kind, from) = (self.kinds[block], self.now.places[block] as usize);
            let to = way[0].slides(kind, from).ends().find(|&to| way[0].slid(kind, from, to) == next)?;
            Some((block, to))
        })
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level as u8, self.kinds.len() as u8];
        out.extend(self.kinds.iter().map(|&k| k as u8));
        out.extend(&self.start);
        write(&self.now, &mut out);
        for positions in [&self.undo, &self.redo] {
            out.extend((positions.len() as u32).to_le_bytes());
            positions.iter().for_each(|p| write(p, &mut out));
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[SAVE_VERSION, level, blocks] = r.take(3)? else { return None };
        let level = Level::from_u8(level)?;
        let kinds: Vec<Kind> = r.take(blocks as usize)?.iter().map(|&k| Kind::from_u8(k)).collect::<Option<_>>()?;
        let start = r.take(kinds.len())?.to_vec();
        let first = layout(&kinds, &start)?;
        if first.empty() != EMPTY || kinds.iter().filter(|&&k| k == Kind::Large).count() != 1 {
            return None;
        }
        // The fewest moves follow from the start, so they aren't saved.
        let fewest = way_out(first)?.len(); // the last one goes out
        let now = r.position(&kinds)?;
        let undo = r.positions(&kinds)?;
        let redo = r.positions(&kinds)?;
        r.0.is_empty().then_some(Game { level, fewest, kinds, start, now, undo, redo })
    }
}

fn layout(kinds: &[Kind], places: &[u8]) -> Option<Layout> {
    let inside = |kind, at| if kind == Kind::Large && at == OUT { GOAL } else { at };
    Layout::new(kinds.iter().zip(places).map(|(&kind, &at)| (kind, inside(kind, at as usize))))
}

fn write(position: &Position, out: &mut Vec<u8>) {
    out.extend(&position.places);
    out.extend(position.moves.to_le_bytes());
    out.push(position.last);
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn position(&mut self, kinds: &[Kind]) -> Option<Position> {
        let places = self.take(kinds.len())?.to_vec();
        layout(kinds, &places)?;
        let moves = self.number()?;
        let last = self.take(1)?[0];
        (last == NONE || (last as usize) < kinds.len()).then_some(Position { places, moves, last })
    }
    fn positions(&mut self, kinds: &[Kind]) -> Option<Vec<Position>> {
        let n = self.number()?;
        (0..n).map(|_| self.position(kinds)).collect()
    }
}
