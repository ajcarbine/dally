//! Playable game state: claimed squares, lines, and notes, unlimited undo and redo,
//! checking, and hints. Nothing here keeps score.

use crate::generator::{generate, Puzzle};
use crate::grid::{bits, Grid, Set, NONE};
use crate::solver::{Level, Reason, Solver, Step};
use dally_rng::Rng;

const SAVE_VERSION: u8 = 2;

/// What the player has put down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    /// The dot that each square is claimed for. A square's opposite is always claimed with it.
    /// The squares a dot touches can only be its own, but they count as claimed only once the
    /// player says so.
    pub owner: Vec<u8>,
    /// The lines drawn by hand. There's never one between two squares of the same galaxy.
    pub drawn: Vec<bool>,
    /// The dots that each square might belong to, as bits. A square's opposite always has the
    /// same note. Only the player adds or removes these.
    notes: Vec<u64>,
}

/// What follows from a board.
struct Layout {
    /// Who has each square, including those that lines close off.
    owner: Vec<u8>,
    /// Drawn or not, there's a line on these edges.
    shut: Vec<bool>,
    finished: Vec<bool>,
    clashes: Marked,
}

/// Squares and edges that have something wrong with them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marked {
    pub squares: Vec<usize>,
    pub edges: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Game {
    puzzle: Puzzle,
    board: Board,
    undo: Vec<Board>,
    redo: Vec<Board>,
    /// Draw the lines that follow from what's claimed. It's a setting, so it isn't saved.
    auto: bool,
}

impl Layout {
    /// Every dot has its whole galaxy, and no squares are left over.
    fn solved(&self) -> bool {
        self.clashes == Marked::default() && !self.finished.contains(&false)
    }
}

impl Board {
    fn new(grid: &Grid) -> Self {
        Board { owner: vec![NONE; grid.squares()], drawn: vec![false; grid.edges.len()], notes: vec![0; grid.squares()] }
    }

    /// Who has each square, with those that the dots touch.
    fn full(&self, grid: &Grid) -> Vec<u8> {
        grid.start().iter().zip(&self.owner).map(|(&home, &claimed)| if home == NONE { claimed } else { home }).collect()
    }

    /// The edges where a claimed square has to have a line: the one beside it can't be in the same
    /// galaxy, because it or its opposite is taken, or would be off the board.
    fn walls(&self, grid: &Grid, owner: &[u8]) -> Vec<bool> {
        let mut out = vec![false; grid.edges.len()];
        for (c, &i) in self.owner.iter().enumerate().filter(|(_, i)| **i != NONE) {
            for &(e, n) in &grid.around[c] {
                out[e] |= !grid.fits(owner, n, i as usize);
            }
        }
        out
    }

    /// The edges opposite this one, for each claimed square beside it. With a line on one, there's
    /// a line on the other.
    fn mirrors(&self, grid: &Grid, e: usize) -> impl Iterator<Item = usize> {
        let [a, b] = grid.edges[e];
        [(a, b), (b, a)].into_iter().filter_map(move |(c, n)| {
            let i = Some(self.owner[c]).filter(|&i| i != NONE)? as usize;
            let (o, across) = (grid.opposite(c, i)?, grid.opposite(n, i)?);
            grid.around[o].iter().find(|&&(_, n)| n == across).map(|&(e, _)| e)
        })
    }

    /// Where a line can't be drawn or taken away, since it follows from the squares.
    fn settled(&self, grid: &Grid, auto: bool) -> Vec<bool> {
        let owner = self.full(grid);
        let walls = self.walls(grid, &owner);
        grid.edges.iter().zip(walls).map(|(&[a, b], wall)| auto && wall || owner[a] != NONE && owner[a] == owner[b]).collect()
    }

    fn layout(&self, grid: &Grid, auto: bool) -> Layout {
        let owner = self.full(grid);
        let mut shut = self.drawn.clone();
        if auto {
            let walls = self.walls(grid, &owner);
            (0..shut.len()).for_each(|e| shut[e] |= walls[e] || self.mirrors(grid, e).any(|m| self.drawn[m]));
        }
        let mut out = self.lay(grid, &owner, shut.clone());
        // Claiming every square is enough, without drawing lines around them.
        let closed = |c: usize| out.finished.get(out.owner[c] as usize) == Some(&true);
        let taken = |c: usize| self.owner[c] != NONE || closed(c) || auto && out.owner[c] != NONE;
        if out.clashes == Marked::default() && out.finished.contains(&false) && (0..grid.squares()).all(taken) {
            let between = |&[a, b]: &[usize; 2]| owner[a] != NONE && owner[b] != NONE && owner[a] != owner[b];
            grid.edges.iter().zip(&mut shut).for_each(|(edge, shut)| *shut |= between(edge));
            let full = self.lay(grid, &owner, shut);
            if full.solved() {
                return full;
            }
            out.clashes = full.clashes;
        }
        out
    }

    fn lay(&self, grid: &Grid, owner: &[u8], shut: Vec<bool>) -> Layout {
        let mut out = Layout { owner: owner.to_vec(), shut, finished: vec![false; grid.dots.len()], clashes: Marked::default() };
        let mut seen = Set::default();
        for first in 0..grid.squares() {
            if seen.contains(first) {
                continue;
            }
            let part = grid.flood(&[first], |_| true, |e| out.shut[e]);
            let squares: Vec<usize> = (0..grid.squares()).filter(|&c| part.contains(c)).collect();
            squares.iter().for_each(|&c| _ = seen.insert(c));
            let mut dots = (0..grid.dots.len()).filter(|&i| part.contains(grid.home[i][0]));
            let (dot, more) = (dots.next(), dots.next().is_some());
            // With more than one dot, there are lines still to come. With one, this is all of its
            // galaxy, and with none, it can't be part of any.
            let wrong = |&c: &usize| match (owner[c], dot) {
                (NONE, _) if more => false,
                (NONE, None) => true,
                (NONE, Some(i)) => !grid.opposite(c, i).is_some_and(|o| part.contains(o)),
                (i, _) => !part.contains(grid.home[i as usize][0]) || !more && !grid.opposite(c, i as usize).is_some_and(|o| part.contains(o)),
            };
            let bad: Vec<usize> = squares.iter().copied().filter(wrong).collect();
            let inside = |e: &usize| out.shut[*e] && grid.edges[*e].iter().all(|&c| part.contains(c));
            let stray: Vec<usize> = if more || !bad.is_empty() { Vec::new() } else { (0..grid.edges.len()).filter(inside).collect() };
            if let (Some(i), false, true, true) = (dot, more, bad.is_empty(), stray.is_empty()) {
                out.finished[i] = true;
                squares.iter().for_each(|&c| out.owner[c] = i as u8);
            }
            out.clashes.squares.extend(bad);
            out.clashes.edges.extend(stray);
        }
        out.clashes.squares.sort_unstable();
        out
    }
}

impl Game {
    /// `None` if the size is out of range.
    pub fn new(w: usize, h: usize, level: Level, seed: u64) -> Option<Self> {
        let puzzle = generate(w, h, level, &mut Rng::new(seed))?;
        let board = Board::new(&puzzle.grid);
        Some(Game { puzzle, board, undo: Vec::new(), redo: Vec::new(), auto: false })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }
    pub fn grid(&self) -> &Grid {
        &self.puzzle.grid
    }
    pub fn board(&self) -> &Board {
        &self.board
    }
    /// Whether to draw the lines that follow from what's claimed.
    pub fn set_auto(&mut self, on: bool) {
        self.auto = on;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn layout(&self) -> Layout {
        self.board.layout(self.grid(), self.auto)
    }
    /// Every square is in a galaxy, and every galaxy is closed off, whether by claiming its squares
    /// or by drawing its lines.
    pub fn solved(&self) -> bool {
        self.layout().solved()
    }
    /// The edges where a line can't be drawn or taken away, since it follows from the squares.
    pub fn settled(&self) -> Vec<bool> {
        self.board.settled(self.grid(), self.auto)
    }
    /// The dot that has each square: it touches it, or claimed it, or lines close it off.
    pub fn owners(&self) -> Vec<u8> {
        self.layout().owner
    }
    /// Which edges have a line, drawn or not.
    pub fn lines(&self) -> Vec<bool> {
        self.layout().shut
    }
    /// Which dots have their whole galaxy.
    pub fn finished(&self) -> Vec<bool> {
        self.layout().finished
    }
    /// What can't be right, whatever comes next: squares closed off with no dot, or cut off from
    /// their own, or with their opposite on the other side of a line, and lines that stop inside
    /// a galaxy.
    pub fn clashes(&self) -> Marked {
        self.layout().clashes
    }

    /// The dots a square could belong to, going only by its opposites.
    pub fn fits(&self, c: usize) -> Vec<usize> {
        let owner = self.owners();
        (0..self.grid().dots.len()).filter(|&i| c < owner.len() && self.grid().fits(&owner, c, i)).collect()
    }

    /// Whether a square has room for notes. One that a dot touches does, until it's claimed.
    fn open(&self, owner: &[u8], c: usize) -> bool {
        owner[c] == NONE || self.board.owner[c] == NONE && self.board.full(self.grid())[c] == owner[c] && !self.finished()[owner[c] as usize]
    }

    /// Each square that isn't taken, with each dot noted for it. Any that can't be right anymore
    /// are for the player to notice.
    pub fn notes(&self) -> Vec<(usize, usize)> {
        let owner = self.owners();
        let open = (0..owner.len()).filter(|&c| self.open(&owner, c));
        open.flat_map(|c| bits(self.board.notes[c]).map(move |i| (c, i))).collect()
    }

    /// Switch to a new board as one undoable move, or as part of the last one. Returns whether it
    /// differed.
    fn commit(&mut self, mut board: Board, join: bool) -> bool {
        let owner = board.full(self.grid());
        for (e, &[a, b]) in self.puzzle.grid.edges.iter().enumerate() {
            board.drawn[e] &= owner[a] == NONE || owner[a] != owner[b];
        }
        if board == self.board {
            return false;
        }
        let old = std::mem::replace(&mut self.board, board);
        if !join || self.undo.is_empty() {
            self.undo.push(old);
        }
        self.redo.clear();
        true
    }

    /// Claim these squares for a dot, along with their opposites. Any that it can't have are left
    /// as they are. Notes in the ones it takes are erased. `again` puts this in place of the last move, so that a
    /// drag can take back squares as well as add them. Returns whether it changed anything, not
    /// counting the move that it replaced.
    pub fn claim(&mut self, dot: usize, squares: &[usize], again: bool) -> bool {
        if self.solved() || dot >= self.grid().dots.len() {
            return false;
        }
        if let Some(board) = self.undo.pop_if(|_| again) {
            self.board = board;
            self.redo.clear();
        }
        let owner = self.owners();
        let mut board = self.board.clone();
        for &c in squares {
            if c < owner.len() && self.grid().fits(&owner, c, dot) {
                let o = self.grid().opposite(c, dot).expect("it fits");
                for c in [c, o] {
                    if board.owner[c] == NONE {
                        self.wipe(&mut board, c);
                    }
                    board.owner[c] = dot as u8;
                }
            }
        }
        self.commit(board, false)
    }

    /// Let go of these squares and their opposites.
    pub fn clear(&mut self, squares: &[usize], join: bool) -> bool {
        if self.solved() {
            return false;
        }
        let mut board = self.board.clone();
        for &c in squares {
            let Some(&i) = board.owner.get(c).filter(|&&i| i != NONE) else { continue };
            let o = self.grid().opposite(c, i as usize).expect("claimed with its opposite");
            board.owner[c] = NONE;
            board.owner[o] = NONE;
        }
        self.commit(board, join)
    }

    /// Draw or take away the lines on these edges. Where it's `settled`, nothing changes.
    pub fn draw(&mut self, edges: &[usize], on: bool, join: bool) -> bool {
        if self.solved() {
            return false;
        }
        let settled = self.settled();
        let mut board = self.board.clone();
        for &e in edges {
            if settled.get(e) == Some(&false) {
                board.drawn[e] = on;
                // One that follows from a line opposite goes along with it.
                self.board.mirrors(self.grid(), e).filter(|_| !on && self.auto).for_each(|m| board.drawn[m] = false);
            }
        }
        self.commit(board, join)
    }

    /// Note that a square might belong to a dot, or take the note away. Its opposite gets the same.
    pub fn note(&mut self, c: usize, dot: usize) -> bool {
        let owner = self.owners();
        if self.solved() || c >= owner.len() || dot >= self.grid().dots.len() || !self.open(&owner, c) {
            return false;
        }
        if !self.noted(c, dot) && !self.grid().fits(&owner, c, dot) {
            return false;
        }
        let mut board = self.board.clone();
        self.flip(&mut board, c, dot);
        self.commit(board, false)
    }

    /// Move a note to another square, or just take it away if it can't go there.
    pub fn move_note(&mut self, from: usize, to: usize, dot: usize) -> bool {
        let owner = self.owners();
        if self.solved() || from >= owner.len() || dot >= self.grid().dots.len() || !self.noted(from, dot) {
            return false;
        }
        let mut board = self.board.clone();
        self.flip(&mut board, from, dot);
        if to < owner.len() && self.open(&owner, to) && self.grid().fits(&owner, to, dot) && board.notes[to] >> dot & 1 == 0 {
            self.flip(&mut board, to, dot);
        }
        self.commit(board, false)
    }

    fn noted(&self, c: usize, dot: usize) -> bool {
        self.board.notes[c] >> dot & 1 == 1
    }

    fn flip(&self, board: &mut Board, c: usize, dot: usize) {
        let o = self.grid().opposite(c, dot).expect("notes have an opposite");
        board.notes[c] ^= 1 << dot;
        board.notes[o] ^= 1 << dot;
    }

    /// Take every note out of a square, with the same ones in their opposites.
    fn wipe(&self, board: &mut Board, c: usize) {
        bits(board.notes[c]).for_each(|i| self.flip(board, c, i));
    }

    /// The same, as a move.
    pub fn clear_notes(&mut self, c: usize, join: bool) -> bool {
        let mut board = self.board.clone();
        if self.solved() || c >= board.notes.len() || !self.open(&self.owners(), c) {
            return false;
        }
        self.wipe(&mut board, c);
        self.commit(board, join)
    }

    /// Back to an empty board. Undoable like anything else.
    pub fn restart(&mut self) -> bool {
        self.commit(Board::new(self.grid()), false)
    }

    pub fn undo(&mut self) -> bool {
        let Some(board) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.board, board));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(board) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.board, board));
        true
    }

    /// Squares claimed for the wrong dot, and lines drawn inside a galaxy. Notes aren't checked.
    pub fn mistakes(&self) -> Marked {
        let right = &self.puzzle.solution;
        let Board { owner, drawn, .. } = &self.board;
        let same = |e: usize| self.grid().edges[e].iter().all(|&c| right[c] == right[self.grid().edges[e][0]]);
        Marked {
            squares: (0..owner.len()).filter(|&c| owner[c] != NONE && owner[c] != right[c]).collect(),
            edges: (0..drawn.len()).filter(|&e| drawn[e] && same(e)).collect(),
        }
    }

    /// Take away everything that `mistakes` lists, as one move.
    pub fn clear_mistakes(&mut self) -> bool {
        let Marked { squares, edges } = self.mistakes();
        let cleared = self.clear(&squares, false);
        self.draw(&edges, false, cleared) || cleared
    }

    /// The easiest next step. `None` when solved, or while something is wrong, since nothing
    /// sound follows from a mistake.
    pub fn hint(&self) -> Option<Step> {
        let layout = self.layout();
        if self.mistakes() != Marked::default() || layout.solved() {
            return None;
        }
        let next = Solver::new(self.grid()).next(&layout.owner, &layout.shut);
        // Then all that's left is squares that dots touch.
        next.or_else(|| {
            let home = self.grid().home.iter().enumerate().filter(|&(i, _)| !layout.finished[i]);
            let (dot, square) = home.flat_map(|(i, home)| home.iter().map(move |&c| (i, c))).find(|&(_, c)| self.board.owner[c] == NONE)?;
            Some(Step { reason: Reason::Opposite, square, dot, because: Vec::new() })
        })
    }

    /// Compact binary snapshot, undo history included.
    pub fn save(&self) -> Vec<u8> {
        let grid = self.grid();
        let mut out = vec![SAVE_VERSION, grid.w as u8, grid.h as u8, grid.dots.len() as u8];
        out.extend(grid.dots.iter().flat_map(|&(x, y)| [x as u8, y as u8]));
        write(&self.board, &mut out);
        for boards in [&self.undo, &self.redo] {
            out.extend((boards.len() as u32).to_le_bytes());
            boards.iter().for_each(|board| write(board, &mut out));
        }
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let &[SAVE_VERSION, w, h, dots] = r.take(4)? else { return None };
        let dots = r.take(dots as usize * 2)?.chunks(2).map(|d| (d[0] as usize, d[1] as usize)).collect();
        let grid = Grid::new(w as usize, h as usize, dots)?;
        // The level and the solution follow from the dots, so they aren't saved.
        let (level, solution) = Solver::new(&grid).solve(Level::Hard)?;
        let board = r.board(&grid)?;
        let undo = r.boards(&grid)?;
        let redo = r.boards(&grid)?;
        r.0.is_empty().then_some(Game { puzzle: Puzzle { grid, level, solution }, board, undo, redo, auto: false })
    }
}

/// Who has each square, a bit for each line, then the notes in pairs of a square and a dot.
fn write(board: &Board, out: &mut Vec<u8>) {
    out.extend(&board.owner);
    out.extend(board.drawn.chunks(8).map(|bits| bits.iter().enumerate().fold(0, |byte, (k, &on)| byte | (on as u8) << k)));
    let notes = board.notes.iter().enumerate().flat_map(|(c, set)| (0..64).filter(move |i| set >> i & 1 == 1).map(move |i| [c as u8, i]));
    let notes: Vec<u8> = notes.flatten().collect();
    out.extend((notes.len() as u16 / 2).to_le_bytes());
    out.extend(notes);
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn board(&mut self, grid: &Grid) -> Option<Board> {
        let owner = self.take(grid.squares())?.to_vec();
        let bits = self.take(grid.edges.len().div_ceil(8))?;
        let drawn: Vec<bool> = (0..grid.edges.len()).map(|e| bits[e / 8] >> (e % 8) & 1 == 1).collect();
        let n = u16::from_le_bytes(self.take(2)?.try_into().ok()?);
        let mut notes = vec![0u64; grid.squares()];
        for note in self.take(n as usize * 2)?.chunks(2) {
            let (c, i) = (note[0] as usize, note[1] as usize);
            if c >= grid.squares() || i >= grid.dots.len() {
                return None;
            }
            notes[c] |= 1 << i;
        }
        let board = Board { owner, drawn, notes };
        let paired = |c: usize, i: usize| grid.opposite(c, i);
        let sound = (0..grid.squares()).all(|c| {
            let i = board.owner[c];
            let claimed = i == NONE || (i as usize) < grid.dots.len() && paired(c, i as usize).is_some_and(|o| board.owner[o] == i);
            claimed && (0..grid.dots.len()).all(|i| board.notes[c] >> i & 1 == 0 || paired(c, i).is_some_and(|o| board.notes[o] >> i & 1 == 1))
        });
        let home = grid.home.iter().enumerate().all(|(i, home)| home.iter().all(|&c| [NONE, i as u8].contains(&board.owner[c])));
        let owner = board.full(grid);
        let lines = grid.edges.iter().zip(&board.drawn).all(|(&[a, b], &drawn)| !drawn || owner[a] == NONE || owner[a] != owner[b]);
        (sound && home && lines).then_some(board)
    }
    fn boards(&mut self, grid: &Grid) -> Option<Vec<Board>> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (0..n).map(|_| self.board(grid)).collect()
    }
}
