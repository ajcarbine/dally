//! WebAssembly bindings. Each game core gets a thin `#[wasm_bindgen]`
//! wrapper here; the UI talks only to these.

use dally_bridges as br;
use dally_galaxies as ga;
use dally_corral as co;
use dally_lightup as lu;
use dally_loopy as lp;
use dally_mahjong as mj;
use dally_mancala as mc;
use dally_minesweeper as ms;
use dally_pinball as pb;
use dally_rubble as rb;
use dally_signpost as sp;
use dally_solitaire as so;
use dally_sudoku as su;
use dally_tricks as tr;
use dally_unequal as uq;
use dally_unruly as un;
use dally_whittle as wh;
use dally_windfall as wf;
use wasm_bindgen::prelude::*;

fn seed(hi: u32, lo: u32) -> u64 {
    ((hi as u64) << 32) | lo as u64
}

fn indices(v: Vec<usize>) -> Vec<u32> {
    v.into_iter().map(|i| i as u32).collect()
}

#[wasm_bindgen]
pub struct Minesweeper {
    game: ms::Game,
}

#[wasm_bindgen]
impl Minesweeper {
    /// `seed_hi`/`seed_lo` form a 64-bit seed. `no_guess` enables Tatham's
    /// guarantee that the board can be solved without guessing.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32, mines: u32, seed_hi: u32, seed_lo: u32, no_guess: bool) -> Minesweeper {
        Minesweeper {
            game: ms::Game::new(width as usize, height as usize, mines as usize, seed(seed_hi, seed_lo), no_guess),
        }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Minesweeper> {
        ms::Game::load(data).map(|game| Minesweeper { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.game.width() as u32
    }
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.game.height() as u32
    }
    #[wasm_bindgen(getter)]
    pub fn mines(&self) -> u32 {
        self.game.mine_count() as u32
    }
    #[wasm_bindgen(getter)]
    pub fn flags(&self) -> u32 {
        self.game.flag_count() as u32
    }
    /// 0 ready, 1 playing, 2 won, 3 lost.
    #[wasm_bindgen(getter)]
    pub fn status(&self) -> u8 {
        self.game.status() as u8
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }

    /// Cell codes: 0–8 opened, 9 hidden, 10 flag, 11 mine, 12 exploded,
    /// 13 wrong flag.
    pub fn board(&self) -> Vec<u8> {
        self.game.board().to_vec()
    }

    /// Returns opened cells in flood-fill order.
    pub fn reveal(&mut self, index: u32) -> Vec<u32> {
        indices(self.game.reveal(index as usize))
    }

    pub fn chord(&mut self, index: u32) -> Vec<u32> {
        indices(self.game.chord(index as usize))
    }

    #[wasm_bindgen(js_name = toggleFlag)]
    pub fn toggle_flag(&mut self, index: u32) -> bool {
        self.game.toggle_flag(index as usize)
    }

    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }

    /// After hitting a mine, show the others and any wrong flags.
    #[wasm_bindgen(js_name = showMines)]
    pub fn show_mines(&mut self) -> bool {
        self.game.show_mines()
    }

    /// A provably safe cell, or -1.
    pub fn hint(&self) -> i32 {
        self.game.hint().map_or(-1, |t| t as i32)
    }
}

fn cells(v: &[u32]) -> Vec<usize> {
    v.iter().map(|&i| i as usize).collect()
}

/// Squares are 0–80 in reading order. Sets of digits are bitmasks: bit 0 is 1.
#[wasm_bindgen]
pub struct Sudoku {
    game: su::Game,
}

#[wasm_bindgen]
impl Sudoku {
    /// `level`: 0 easy, 1 medium, 2 hard, 3 expert.
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed_hi: u32, seed_lo: u32) -> Sudoku {
        let level = su::Level::from_u8(level).unwrap_or(su::Level::Easy);
        Sudoku { game: su::Game::new(level, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Sudoku> {
        su::Game::load(data).map(|game| Sudoku { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level() as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    pub fn givens(&self) -> Vec<u8> {
        self.game.givens().to_vec()
    }
    /// Digits on the board, 0 for empty.
    pub fn values(&self) -> Vec<u8> {
        self.game.values().to_vec()
    }
    pub fn notes(&self) -> Vec<u16> {
        self.game.notes().to_vec()
    }
    /// Squares whose digit repeats in a row, column, or box.
    pub fn clashes(&self) -> Vec<u32> {
        indices(self.game.clashes())
    }
    /// Squares whose digit isn't the solution's.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    pub fn place(&mut self, cell: u32, digit: u8, tidy: bool) -> bool {
        self.game.place(cell as usize, digit, tidy)
    }
    #[wasm_bindgen(js_name = toggleNote)]
    pub fn toggle_note(&mut self, selection: &[u32], digit: u8) -> bool {
        self.game.toggle_note(&cells(selection), digit)
    }
    pub fn erase(&mut self, selection: &[u32]) -> bool {
        self.game.erase(&cells(selection))
    }
    #[wasm_bindgen(js_name = fillNotes)]
    pub fn fill_notes(&mut self) -> bool {
        self.game.fill_notes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next step, or undefined if solved or a digit is wrong.
    pub fn hint(&self) -> Option<SudokuHint> {
        self.game.hint().map(|hint| SudokuHint { hint })
    }
    #[wasm_bindgen(js_name = applyHint)]
    pub fn apply_hint(&mut self, tidy: bool) -> bool {
        self.game.apply_hint(tidy)
    }
}

#[wasm_bindgen]
pub struct SudokuHint {
    hint: su::Hint,
}

#[wasm_bindgen]
impl SudokuHint {
    /// 0 hidden single, 1 naked single, 2 locked digit, 3 naked pair,
    /// 4 hidden pair, 5 naked triple, 6 hidden triple, 7 X-wing, 8 XY-wing,
    /// 9 swordfish, 10 XYZ-wing.
    #[wasm_bindgen(getter)]
    pub fn technique(&self) -> u8 {
        self.hint.step.technique as u8
    }
    /// 0–8 rows, 9–17 columns, 18–26 boxes.
    pub fn houses(&self) -> Vec<u32> {
        indices(self.hint.step.houses.clone())
    }
    /// Squares in the pattern. For a placement, the square to fill.
    pub fn cells(&self) -> Vec<u32> {
        indices(self.hint.step.cells.clone())
    }
    #[wasm_bindgen(getter)]
    pub fn digits(&self) -> u16 {
        self.hint.step.digits
    }
    /// Digit to place, or 0 if the step only rules digits out.
    #[wasm_bindgen(getter)]
    pub fn place(&self) -> u8 {
        self.hint.step.place
    }
    /// Digits ruled out in each of the 81 squares.
    pub fn eliminated(&self) -> Vec<u16> {
        let mut out = vec![0; 81];
        for &(cell, set) in &self.hint.step.eliminate {
            out[cell] |= set;
        }
        out
    }
    /// What each of the 81 squares can hold before the step.
    pub fn marks(&self) -> Vec<u16> {
        self.hint.marks.to_vec()
    }
}

/// Cards are 0–51: suit × 13 + rank, suits in the order ♠ ♥ ♣ ♦, aces 0.
/// Places are 0–7 columns, 8–11 free cells, 12–15 foundations in suit order,
/// 16 waste, 17 stock, 18 cards taken out of play in Pyramid. In Golf,
/// TriPeaks, and Pyramid, each card dealt out has its own place from 20 on, by
/// row, and the waste is the pile that Golf and TriPeaks play to.
#[wasm_bindgen]
pub struct Solitaire {
    game: so::Game,
}

#[wasm_bindgen]
impl Solitaire {
    /// `kind`: 0 Klondike drawing one, 1 Klondike drawing three, 2 FreeCell,
    /// 3 Yukon, 4 Golf, 5 TriPeaks, 6 Pyramid, 7–9 Spider with one, two, or
    /// four suits.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: u8, seed_hi: u32, seed_lo: u32) -> Solitaire {
        let kind = so::Kind::from_u8(kind).unwrap_or(so::Kind::KlondikeOne);
        Solitaire { game: so::Game::new(kind, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Solitaire> {
        so::Game::load(data).map(|game| Solitaire { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> u8 {
        self.game.kind() as u8
    }
    #[wasm_bindgen(getter)]
    pub fn won(&self) -> bool {
        self.game.won()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }
    /// No card can go anywhere.
    #[wasm_bindgen(getter)]
    pub fn stuck(&self) -> bool {
        self.game.table().stuck()
    }
    /// Every card in the columns is face up, and putting cards up, drawing as
    /// needed, is all that's left to do.
    #[wasm_bindgen(getter)]
    pub fn finishable(&self) -> bool {
        self.game.finishable()
    }

    /// Three numbers for each card in turn: its place, its position there
    /// counting from the bottom, and 1 if it's face up.
    pub fn layout(&self) -> Vec<u8> {
        self.game.table().layout().into_iter().flat_map(|(place, at, up)| [place, at, up as u8]).collect()
    }
    /// Places the last `count` cards of `from` can go.
    pub fn targets(&self, from: u8, count: u8) -> Vec<u32> {
        indices(self.game.table().targets(from as usize, count as usize))
    }
    /// Whether there's a card in a place that can be played, or would be if
    /// something matched it. Only for Golf, TriPeaks, and Pyramid.
    pub fn free(&self, place: u8) -> bool {
        self.game.table().free(place as usize)
    }
    /// The one a tap should choose, or -1.
    pub fn best(&self, from: u8, count: u8) -> i32 {
        self.game.table().best(from as usize, count as usize).map_or(-1, |p| p as i32)
    }

    #[wasm_bindgen(js_name = move)]
    pub fn shift(&mut self, from: u8, to: u8, count: u8) -> bool {
        self.game.play(so::Move { from, to, count })
    }
    /// Draw from the stock, or turn the waste over if it's empty.
    pub fn draw(&mut self) -> bool {
        self.game.play(so::Move::DRAW)
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }
    /// Undo everything.
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Undo to the latest point a win can be found from.
    pub fn rewind(&mut self) -> bool {
        self.game.rewind()
    }
    #[wasm_bindgen(js_name = finishStep)]
    pub fn finish_step(&mut self) -> bool {
        self.game.finish_step()
    }
    /// The next move of a way to win, as from, to, count. A draw has from 17.
    /// Undefined if no way can be found.
    pub fn hint(&mut self) -> Option<Vec<u8>> {
        self.game.hint().map(|m| vec![m.from, m.to, m.count])
    }
}

/// Hearts and Spades. Cards are numbered as in Solitaire. Seats are 0–3
/// clockwise: you, left, across, and right.
#[wasm_bindgen]
pub struct Tricks {
    game: tr::Game,
}

/// Aces are low in the numbers the UI uses, and high in the core's.
fn from_core(c: tr::Card) -> u8 {
    c / 13 * 13 + (c % 13 + 1) % 13
}
fn to_core(c: u8) -> tr::Card {
    c / 13 * 13 + (c % 13 + 12) % 13
}
fn card_list(set: tr::Set) -> Vec<u8> {
    tr::cards::cards(set).map(from_core).collect()
}
fn card_set(cards: &[u8]) -> tr::Set {
    cards.iter().filter(|&&c| c < 52).fold(0, |s, &c| s | tr::cards::only(to_core(c)))
}
fn trick(t: &tr::Trick) -> Vec<u8> {
    t.played().iter().enumerate().flat_map(|(i, &c)| [t.seat(i) as u8, from_core(c)]).collect()
}

#[wasm_bindgen]
impl Tricks {
    /// `short` ends the game at half the usual score.
    #[wasm_bindgen(constructor)]
    pub fn new(spades: bool, short: bool, seed_hi: u32, seed_lo: u32) -> Tricks {
        let kind = if spades { tr::Kind::Spades } else { tr::Kind::Hearts };
        Tricks { game: tr::Game::new(kind, short, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Tricks> {
        tr::Game::load(data).map(|game| Tricks { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn spades(&self) -> bool {
        self.game.table().kind() == tr::Kind::Spades
    }
    #[wasm_bindgen(getter)]
    pub fn short(&self) -> bool {
        self.game.short()
    }
    /// 0 passing cards, 1 bidding, 2 playing, 3 between hands, 4 over.
    #[wasm_bindgen(getter)]
    pub fn phase(&self) -> u8 {
        self.game.table().phase as u8
    }
    /// The seat whose turn it is, or -1 when the game is over.
    #[wasm_bindgen(getter)]
    pub fn turn(&self) -> i32 {
        self.game.table().turn().map_or(-1, |s| s as i32)
    }
    /// Which hand this is, counting from 0.
    #[wasm_bindgen(getter)]
    pub fn hand(&self) -> u32 {
        self.game.table().hand
    }
    /// The seat that dealt this hand of Spades.
    #[wasm_bindgen(getter)]
    pub fn dealer(&self) -> u8 {
        self.game.table().dealer() as u8
    }
    /// How well a computer player plays: 0 easy, 1 medium, 2 hard.
    pub fn level(&self, seat: usize) -> u8 {
        self.game.level(seat % 4) as u8
    }
    /// Takes effect from that player's next move.
    #[wasm_bindgen(js_name = setLevel)]
    pub fn set_level(&mut self, seat: usize, level: u8) {
        self.game.set_level(seat % 4, tr::Level::ALL[level.min(2) as usize]);
    }
    /// The seat your cards go to this hand, or 0 if everyone keeps theirs.
    #[wasm_bindgen(getter, js_name = passTo)]
    pub fn pass_to(&self) -> u8 {
        self.game.table().pass_to() as u8
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// The cards a seat holds.
    pub fn holds(&self, seat: usize) -> Vec<u8> {
        card_list(self.game.table().round.hands[seat % 4])
    }
    /// The cards passed to you this hand, once they have been.
    pub fn received(&self) -> Vec<u8> {
        let t = self.game.table();
        let from = (4 - t.pass_to()) % 4;
        if t.phase == tr::Phase::Pass || from == 0 { Vec::new() } else { card_list(t.gave[from]) }
    }
    /// The cards you may play, on your turn.
    pub fn legal(&self) -> Vec<u8> {
        let t = self.game.table();
        if t.phase == tr::Phase::Play && t.turn() == Some(0) { card_list(t.round.legal()) } else { Vec::new() }
    }
    /// The trick being played: a seat and its card for each, in order.
    pub fn trick(&self) -> Vec<u8> {
        trick(&self.game.table().round.trick)
    }
    /// The one before it this hand, in the same form. Empty if there isn't one.
    #[wasm_bindgen(js_name = lastTrick)]
    pub fn last_trick(&self) -> Vec<u8> {
        trick(&self.game.table().round.last)
    }
    /// The seat that took it, or -1.
    #[wasm_bindgen(getter)]
    pub fn taker(&self) -> i32 {
        let r = &self.game.table().round;
        if r.last.len == 0 { -1 } else { r.last.best(r.kind).0 as i32 }
    }
    /// The seat that's winning the trick being played, or -1.
    #[wasm_bindgen(getter)]
    pub fn winning(&self) -> i32 {
        let r = &self.game.table().round;
        if r.trick.len == 0 { -1 } else { r.trick.best(r.kind).0 as i32 }
    }

    /// Whether a heart (or a spade, in Spades) has been played this hand, so they can be led.
    #[wasm_bindgen(getter)]
    pub fn broken(&self) -> bool {
        self.game.table().round.broken
    }

    /// Each seat's score. In Spades, partners have the same.
    pub fn scores(&self) -> Vec<i32> {
        self.game.table().scores.to_vec()
    }
    /// What the hand that just ended changed each score by.
    pub fn change(&self) -> Vec<i32> {
        self.game.table().change.to_vec()
    }
    /// Points each seat has taken this hand, in Hearts.
    pub fn points(&self) -> Vec<u8> {
        self.game.table().round.points.to_vec()
    }
    /// Tricks each seat has taken this hand.
    pub fn tricks(&self) -> Vec<u8> {
        self.game.table().round.tricks.to_vec()
    }
    /// Each seat's bid, or -1. 0 is nil.
    pub fn bids(&self) -> Vec<i32> {
        self.game.table().round.bids.iter().map(|&b| if b == tr::round::NO_BID { -1 } else { b.into() }).collect()
    }
    /// Extra tricks since the last penalty: yours and your partner's, then theirs.
    pub fn bags(&self) -> Vec<u8> {
        self.game.table().bags.to_vec()
    }
    /// The seats that won, once the game is over.
    pub fn winners(&self) -> Vec<u8> {
        let won = self.game.table().winners();
        (0..4).filter(|s| won >> s & 1 == 1).collect()
    }

    /// Your moves. Each is false if it isn't allowed.
    pub fn play(&mut self, card: u8) -> bool {
        card < 52 && self.game.act(tr::Act::Play(to_core(card)))
    }
    pub fn pass(&mut self, cards: &[u8]) -> bool {
        self.game.act(tr::Act::Pass(card_set(cards)))
    }
    pub fn bid(&mut self, tricks: u8) -> bool {
        self.game.act(tr::Act::Bid(tricks))
    }
    pub fn deal(&mut self) -> bool {
        self.game.act(tr::Act::Deal)
    }
    /// One computer player's move. False if there's none to make.
    pub fn step(&mut self) -> bool {
        self.game.step()
    }

    /// Back to your last decision, with everything since taken back.
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// What a hard computer player would do in your place: a card to play, three to
    /// pass, or a bid, going by the phase. Undefined if it isn't your turn.
    pub fn hint(&self) -> Option<Vec<u8>> {
        self.game.hint().map(|act| match act {
            tr::Act::Play(c) => vec![from_core(c)],
            tr::Act::Pass(set) => card_list(set),
            tr::Act::Bid(n) => vec![n],
            tr::Act::Deal => Vec::new(),
        })
    }
}

/// Squares are in reading order. A link leads from one square to the next.
#[wasm_bindgen]
pub struct Signpost {
    game: sp::Game,
}

#[wasm_bindgen]
impl Signpost {
    /// A `size` × `size` puzzle, 4 to 7. With `corners`, the path runs from the
    /// top left to the bottom right.
    #[wasm_bindgen(constructor)]
    pub fn new(size: u8, corners: bool, seed_hi: u32, seed_lo: u32) -> Signpost {
        Signpost { game: sp::Game::new(size as usize, corners, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Signpost> {
        sp::Game::load(data).map(|game| Signpost { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn size(&self) -> u8 {
        self.game.puzzle().grid.w as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Which way each arrow points: 0–7, clockwise from up.
    pub fn directions(&self) -> Vec<u8> {
        self.game.puzzle().grid.dirs.clone()
    }
    pub fn givens(&self) -> Vec<u8> {
        self.game.puzzle().givens.clone()
    }
    /// Known numbers, printed ones included. 0 elsewhere.
    pub fn numbers(&self) -> Vec<u8> {
        self.game.position().numbers
    }
    /// The letter of each chain without a number, from 1. 0 elsewhere.
    pub fn letters(&self) -> Vec<u8> {
        self.game.letters().to_vec()
    }
    /// How far along its chain each square is, from 0.
    pub fn places(&self) -> Vec<u8> {
        self.game.places()
    }
    /// The square each one leads to, 255 for none.
    pub fn next(&self) -> Vec<u8> {
        self.game.next().to_vec()
    }
    /// The square that leads to each one, 255 for none.
    pub fn prev(&self) -> Vec<u8> {
        self.game.position().prev
    }

    /// Squares this one's arrow could be linked to.
    pub fn targets(&self, cell: u32) -> Vec<u32> {
        indices(self.game.position().targets(cell as usize))
    }
    /// Squares whose arrow could be linked to this one.
    pub fn sources(&self, cell: u32) -> Vec<u32> {
        indices(self.game.position().sources(cell as usize))
    }
    /// Consecutive numbers where the first doesn't point at the second.
    pub fn clashes(&self) -> Vec<u32> {
        indices(self.game.clashes())
    }
    /// Squares whose link isn't the solution's.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    /// 0 linked, 1 not allowed, 2 the numbers have no room for it.
    pub fn link(&mut self, from: u32, to: u32) -> u8 {
        self.game.link(from as usize, to as usize).map_or_else(|why| why as u8, |()| 0)
    }
    /// What the board would say if two squares were linked, or undefined if they
    /// can't be. As the conflict (0 none, 1 leaves numbers that can't connect,
    /// 2 no room), then five numbers for each square that would change: the
    /// square, its number, letter, and place, and 1 if it's part of the conflict.
    pub fn preview(&self, from: u32, to: u32) -> Option<Vec<u8>> {
        self.game.preview(from as usize, to as usize).map(|p| {
            let changes = p.changes.iter().flat_map(|c| {
                [c.cell as u8, c.label.number, c.label.letter, c.label.place, c.bad as u8]
            });
            std::iter::once(p.conflict as u8).chain(changes).collect()
        })
    }
    #[wasm_bindgen(js_name = canCut)]
    pub fn can_cut(&self, cell: u32) -> bool {
        self.game.cuttable(cell as usize).is_some()
    }
    /// Take away the link out of a square, or if it has none, the one into it.
    pub fn cut(&mut self, cell: u32) -> bool {
        self.game.cut(cell as usize)
    }
    #[wasm_bindgen(js_name = cutMistakes)]
    pub fn cut_mistakes(&mut self) -> bool {
        self.game.cut_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the squares whose links changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the squares whose links changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next link, or undefined if solved or a link is wrong. As
    /// from, to, reason, then the squares ruled out only by counting.
    /// Reasons: 0 consecutive numbers, 1 `from` has one way out, 2 `to` has one
    /// way in.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|s| {
            let mut out = vec![s.from as u32, s.to as u32, s.reason as u32];
            out.extend(indices(s.crowded));
            out
        })
    }
}

/// Cells are in reading order, 10 to a row. Odd rows are shifted right by half
/// a bubble and leave their last cell out. Lengths are in bubbles.
#[wasm_bindgen]
pub struct Windfall {
    game: wf::Game,
}

/// Where a shot goes, and what it does there.
#[wasm_bindgen]
pub struct WindfallShot {
    path: Vec<(f64, f64)>,
    cell: Option<usize>,
    clears: usize,
    popped: Vec<usize>,
    dropped: Vec<usize>,
    freed: Vec<(usize, u8)>,
    points: u32,
}

#[wasm_bindgen]
impl WindfallShot {
    /// x and y of the start, each bounce, and where it touches something.
    #[wasm_bindgen(getter)]
    pub fn path(&self) -> Vec<f64> {
        self.path.iter().flat_map(|&(x, y)| [x, y]).collect()
    }
    /// Where it sticks, or -1 if there's no room.
    #[wasm_bindgen(getter)]
    pub fn cell(&self) -> i32 {
        self.cell.map_or(-1, |c| c as i32)
    }
    /// How many bubbles go, the one shot included if it's a color.
    #[wasm_bindgen(getter)]
    pub fn clears(&self) -> u32 {
        self.clears as u32
    }
    /// The group it popped, nearest first. Empty for an aim.
    #[wasm_bindgen(getter)]
    pub fn popped(&self) -> Vec<u32> {
        indices(self.popped.clone())
    }
    /// What fell with nothing to hang from. Empty for an aim.
    #[wasm_bindgen(getter)]
    pub fn dropped(&self) -> Vec<u32> {
        indices(self.dropped.clone())
    }
    /// Pairs of a cell that held a power-up, and the bubble it now is. Empty for
    /// an aim.
    #[wasm_bindgen(getter)]
    pub fn freed(&self) -> Vec<u32> {
        self.freed.iter().flat_map(|&(cell, power)| [cell as u32, power as u32]).collect()
    }
    /// 0 for an aim.
    #[wasm_bindgen(getter)]
    pub fn points(&self) -> u32 {
        self.points
    }
}

#[wasm_bindgen]
impl Windfall {
    /// `level` is 0 to 2, easiest first. If it's `endless`, rows never stop coming.
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, endless: bool, seed_hi: u32, seed_lo: u32) -> Windfall {
        let make = if endless { wf::Game::endless } else { wf::Game::new };
        Windfall { game: make(level, seed(seed_hi, seed_lo)) }
    }
    #[wasm_bindgen(getter)]
    pub fn endless(&self) -> bool {
        self.game.is_endless()
    }
    /// How many rows have been put in above the first ones, which only an endless game does. Each one
    /// adds a row to the number of every cell, and takes one from `down`.
    #[wasm_bindgen(getter)]
    pub fn added(&self) -> u32 {
        self.game.added()
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Windfall> {
        wf::Game::load(data).map(|game| Windfall { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level()
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    /// How far down the first row is. Below 0, that many rows are out of sight
    /// above the ceiling. Above it, the ceiling has come down.
    #[wasm_bindgen(getter)]
    pub fn down(&self) -> i32 {
        self.game.board().down as i32
    }
    /// For this board only.
    #[wasm_bindgen(getter)]
    pub fn points(&self) -> u32 {
        self.game.points()
    }
    /// Shots since they last brought everything down.
    #[wasm_bindgen(getter)]
    pub fn since(&self) -> u8 {
        self.game.pace().0
    }
    /// How many of those it takes. 0 if they never do.
    #[wasm_bindgen(getter)]
    pub fn pace(&self) -> u8 {
        self.game.pace().1
    }
    /// How wide a bubble is while it moves.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> f64 {
        self.game.size()
    }
    /// A bubble is past the last row, or no shot fits above it.
    #[wasm_bindgen(getter)]
    pub fn stuck(&self) -> bool {
        self.game.stuck()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Each cell's color, from 1. 0 is empty. Rows out of sight come first.
    pub fn board(&self) -> Vec<u8> {
        self.game.board().cells.to_vec()
    }
    /// The next two colors. 0 once the board is clear.
    pub fn hand(&self) -> Vec<u8> {
        self.game.hand().to_vec()
    }
    /// Power-ups that were freed and not yet shot, numbered from 11, oldest first.
    pub fn stash(&self) -> Vec<u8> {
        self.game.stash()
    }
    /// The one of those that goes before what's in hand, or 0.
    #[wasm_bindgen(getter)]
    pub fn loaded(&self) -> u8 {
        self.game.loaded()
    }
    /// Returns whether it was there to load.
    #[wasm_bindgen(js_name = loadPower)]
    pub fn load_power(&mut self, power: u8) -> bool {
        self.game.load_power(power)
    }
    /// Get the bubble that a hint is for ready to shoot.
    pub fn follow(&mut self, swap: bool, power: u8) {
        self.game.follow(&wf::Hint { degrees: 0.0, swap, power, clears: 0, group: 0 });
    }

    /// What `shoot` would do. Degrees are clockwise from straight up.
    pub fn aim(&self, degrees: f64) -> WindfallShot {
        let (wf::Trace { path, cell, .. }, clears) = self.game.aim(degrees);
        WindfallShot { path, cell, clears, popped: Vec::new(), dropped: Vec::new(), freed: Vec::new(), points: 0 }
    }
    /// Returns undefined, with nothing changed, if there's no room.
    pub fn shoot(&mut self, degrees: f64) -> Option<WindfallShot> {
        self.game.shoot(degrees).map(|wf::Outcome { path, cell, cleared, freed, points, .. }| WindfallShot {
            path,
            cell: Some(cell),
            clears: cleared.len(),
            popped: cleared.popped,
            dropped: cleared.dropped,
            freed,
            points,
        })
    }
    /// Trade the two colors, or put back the power-up that's loaded. Returns
    /// whether that changed what goes next.
    pub fn swap(&mut self) -> bool {
        self.game.swap()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }

    /// The best shot right now, as degrees, 1 to swap first, the power-up to load
    /// first or 0, how many bubbles it clears, and how many of its color it joins,
    /// itself included.
    pub fn hint(&self) -> Option<Vec<f64>> {
        self.game.hint().map(|h| vec![h.degrees, h.swap as u8 as f64, h.power as f64, h.clears as f64, h.group as f64])
    }
}

/// Cells are in reading order, 10 to a row, counted from the top wherever it
/// is. Lengths are in bricks' widths.
#[wasm_bindgen]
pub struct Rubble {
    game: rb::Game,
}

#[wasm_bindgen]
impl Rubble {
    /// `level` is 0 to 2, easiest first.
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed_hi: u32, seed_lo: u32) -> Rubble {
        Rubble { game: rb::Game::new(level, seed(seed_hi, seed_lo)) }
    }
    /// A new game, on a board in a different style from this one.
    pub fn another(&self, level: u8, seed_hi: u32, seed_lo: u32) -> Rubble {
        Rubble { game: self.game.another(level, seed(seed_hi, seed_lo)) }
    }

    /// The next board, once this one is cleared. Balls and points carry over.
    pub fn next(&self, seed_hi: u32, seed_lo: u32) -> Rubble {
        Rubble { game: self.game.next(seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Rubble> {
        rb::Game::load(data).map(|game| Rubble { game })
    }
    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level()
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    /// Out of balls, or a brick is past the line.
    #[wasm_bindgen(getter)]
    pub fn over(&self) -> bool {
        self.game.over()
    }
    #[wasm_bindgen(getter)]
    pub fn crushed(&self) -> bool {
        self.game.crushed()
    }
    /// The ball is in motion.
    #[wasm_bindgen(getter)]
    pub fn flying(&self) -> bool {
        self.game.flying()
    }
    #[wasm_bindgen(getter)]
    pub fn started(&self) -> bool {
        self.game.started()
    }
    /// Balls left. However many are in play, they count as one.
    #[wasm_bindgen(getter)]
    pub fn balls(&self) -> u8 {
        self.game.balls()
    }
    #[wasm_bindgen(getter)]
    pub fn points(&self) -> u32 {
        self.game.points()
    }
    /// Boards cleared before this one.
    #[wasm_bindgen(getter)]
    pub fn cleared(&self) -> u16 {
        self.game.cleared()
    }
    /// Rows the bricks have come down.
    #[wasm_bindgen(getter)]
    pub fn lowered(&self) -> u32 {
        self.game.lowered() as u32
    }
    /// Bounces off the paddle that count toward bringing the bricks down.
    #[wasm_bindgen(getter)]
    pub fn bounces(&self) -> u8 {
        self.game.bounces().0
    }
    /// How many of those it takes. 0 if bounces never do.
    #[wasm_bindgen(getter)]
    pub fn patience(&self) -> u8 {
        self.game.bounces().1
    }
    /// The middle of the paddle.
    #[wasm_bindgen(getter)]
    pub fn paddle(&self) -> f64 {
        self.game.paddle().0
    }
    /// How wide the paddle is.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f64 {
        self.game.paddle().1
    }
    /// How far the bricks have come down right now, on their way there.
    #[wasm_bindgen(getter)]
    pub fn depth(&self) -> f64 {
        self.game.depth()
    }
    /// Seconds until the paddle is back to its usual width.
    #[wasm_bindgen(getter)]
    pub fn wide(&self) -> f64 {
        self.game.wide()
    }
    /// x and y of the middle of each ball in play, or of the one at rest.
    #[wasm_bindgen(js_name = inPlay)]
    pub fn in_play(&self) -> Vec<f64> {
        self.game.in_play().into_iter().flat_map(|(x, y)| [x, y]).collect()
    }
    /// Falling power-ups: a number to tell each apart, which one it is, x, and y.
    pub fn drops(&self) -> Vec<f64> {
        self.game.drops().iter().flat_map(|d| [d.id as f64, d.power as u8 as f64, d.x, d.y]).collect()
    }
    /// Moving bricks: what each is, as in `bricks`, its row, and its left side.
    pub fn movers(&self) -> Vec<f64> {
        self.game.movers().flat_map(|(b, row, x)| [rb::Brick::pack(b) as f64, row as f64, x]).collect()
    }
    /// The brick in each cell. Bits 0 and 1 are the hits it still takes, 2 and 3
    /// its kind (plain, bursting, solid, or moving), and the rest the power-up it
    /// holds, from 1. 0 is a gap.
    pub fn bricks(&self) -> Vec<u8> {
        self.game.bricks().iter().map(|&b| rb::Brick::pack(b)).collect()
    }

    /// The color of the brick that starts in each cell, from 1, or 0 for none.
    pub fn paints(&self) -> Vec<u8> {
        self.game.paints().to_vec()
    }
    /// The same for the moving bricks, in order.
    #[wasm_bindgen(js_name = moverPaints)]
    pub fn mover_paints(&self) -> Vec<u8> {
        self.game.mover_paints().collect()
    }

    pub fn steer(&mut self, x: f64) {
        self.game.steer(x);
    }
    /// Degrees are clockwise from straight up.
    pub fn launch(&mut self, degrees: f64) -> bool {
        self.game.launch(degrees)
    }
    pub fn restart(&mut self) {
        self.game.restart();
    }
    /// Let time pass. Returns what happened, in threes: 0, a cell, and what's
    /// left of its brick; 1, a moving brick's place in `movers`, and what's left
    /// of it; 2, the power-up caught, and 0; or 3, where a ball came down on the
    /// paddle, from 0 at the left end to 200 at the right, and 0.
    pub fn advance(&mut self, seconds: f64) -> Vec<u8> {
        let numbers = |e| match e {
            rb::Event::Hit(cell, left) => [0, cell as u8, rb::Brick::pack(left)],
            rb::Event::HitMover(i, left) => [1, i as u8, rb::Brick::pack(left)],
            rb::Event::Caught(power) => [2, power as u8, 0],
            rb::Event::Bounced(spot) => [3, (spot + 100) as u8, 0],
        };
        self.game.advance(seconds).into_iter().flat_map(numbers).collect()
    }
}

/// Squares are in reading order. Sets of numbers are bitmasks: bit 0 is 1.
#[wasm_bindgen]
pub struct Unequal {
    game: uq::Game,
}

#[wasm_bindgen]
impl Unequal {
    /// `size` is 4 to 7. Anything else gets 5. `mode`: 0 unequal, 1 adjacent.
    /// `level`: 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(size: u8, mode: u8, level: u8, seed_hi: u32, seed_lo: u32) -> Unequal {
        let mode = uq::Mode::from_u8(mode).unwrap_or(uq::Mode::Unequal);
        let level = uq::Level::from_u8(level).unwrap_or(uq::Level::Easy);
        let seed = seed(seed_hi, seed_lo);
        let game = uq::Game::new(size as usize, mode, level, seed).or_else(|| uq::Game::new(5, mode, level, seed));
        Unequal { game: game.expect("5 is in range") }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Unequal> {
        uq::Game::load(data).map(|game| Unequal { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn size(&self) -> u8 {
        self.game.rules().size as u8
    }
    /// 0 unequal, 1 adjacent.
    #[wasm_bindgen(getter)]
    pub fn mode(&self) -> u8 {
        self.game.rules().mode() as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Two squares for each sign, the lower one first. None in adjacent.
    pub fn signs(&self) -> Vec<u32> {
        self.game.rules().signs.iter().flat_map(|s| [s.low as u32, s.high as u32]).collect()
    }
    /// For adjacent, every two squares that touch, and 1 if there's a bar between them or 0 if not.
    pub fn gaps(&self) -> Vec<u32> {
        self.game.rules().gaps.iter().flat_map(|g| [g.cells[0] as u32, g.cells[1] as u32, g.bar as u32]).collect()
    }
    pub fn givens(&self) -> Vec<u8> {
        self.game.puzzle().givens.clone()
    }
    /// Numbers on the board, 0 for empty.
    pub fn values(&self) -> Vec<u8> {
        self.game.values()
    }
    pub fn notes(&self) -> Vec<u16> {
        self.game.notes()
    }
    /// Squares whose number repeats in a row or column.
    pub fn clashes(&self) -> Vec<u32> {
        indices(self.game.clashes())
    }
    /// Signs that can't be true, by their place in `signs()`, or in `gaps()` for adjacent.
    pub fn broken(&self) -> Vec<u32> {
        indices(self.game.broken())
    }
    /// Squares whose number isn't the solution's.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    pub fn place(&mut self, cell: u32, number: u8, tidy: bool) -> bool {
        self.game.place(cell as usize, number, tidy)
    }
    #[wasm_bindgen(js_name = toggleNote)]
    pub fn toggle_note(&mut self, selection: &[u32], number: u8) -> bool {
        self.game.toggle_note(&cells(selection), number)
    }
    pub fn erase(&mut self, selection: &[u32]) -> bool {
        self.game.erase(&cells(selection))
    }
    #[wasm_bindgen(js_name = fillNotes)]
    pub fn fill_notes(&mut self) -> bool {
        self.game.fill_notes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The next step to the easiest number, or undefined if solved or a number is wrong.
    pub fn hint(&self) -> Option<UnequalHint> {
        self.game.hint().map(|hint| UnequalHint { hint })
    }
    #[wasm_bindgen(js_name = applyHint)]
    pub fn apply_hint(&mut self, tidy: bool) -> bool {
        self.game.apply_hint(tidy)
    }
}

/// The same shape as `SudokuHint`.
#[wasm_bindgen]
pub struct UnequalHint {
    hint: uq::Hint,
}

#[wasm_bindgen]
impl UnequalHint {
    /// 0 hidden single, 1 naked single, 2 run of signs, 3 across a bar, 4 between
    /// two higher or two lower, 5 bars in a line, 6 across a gap with no bar,
    /// 7 naked pair, 8 hidden pair, 9 naked triple, 10 hidden triple, 11 X-wing,
    /// 12 XY-wing, 13 swordfish.
    #[wasm_bindgen(getter)]
    pub fn technique(&self) -> u8 {
        self.hint.step.technique as u8
    }
    /// Rows first, then columns.
    pub fn houses(&self) -> Vec<u32> {
        indices(self.hint.step.lines.clone())
    }
    /// A run is in order, ending with the square that limits the rest. For 4,
    /// the one between comes first. For 3 and 6, the one that limits the other
    /// comes last.
    pub fn cells(&self) -> Vec<u32> {
        indices(self.hint.step.cells.clone())
    }
    #[wasm_bindgen(getter)]
    pub fn digits(&self) -> u16 {
        self.hint.step.numbers
    }
    /// Number to place in the first of `cells`, or 0.
    #[wasm_bindgen(getter)]
    pub fn place(&self) -> u8 {
        self.hint.step.place
    }
    /// Numbers ruled out, for each square.
    pub fn eliminated(&self) -> Vec<u16> {
        let mut out = vec![0; self.hint.marks.len()];
        for &(cell, set) in &self.hint.step.eliminate {
            out[cell] |= set;
        }
        out
    }
    /// What each empty square can hold when the step applies.
    pub fn marks(&self) -> Vec<u16> {
        self.hint.marks.clone()
    }
}

/// Squares are in reading order. Colors are 1 and 2, or up to 3, and 0 is empty.
#[wasm_bindgen]
pub struct Unruly {
    game: un::Game,
}

#[wasm_bindgen]
impl Unruly {
    /// `colors` is 2 or 3, and has to go into both sides, which are 6 to 14, or
    /// 9 to 14 with three. Anything else gets a small board with two. With `unique`, no two rows are
    /// the same, and no two columns. `level`: 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u8, height: u8, colors: u8, level: u8, unique: bool, seed_hi: u32, seed_lo: u32) -> Unruly {
        let rules = un::Rules::new(width as usize, height as usize, colors as usize, unique);
        let rules = rules.unwrap_or(un::Rules { w: 6, h: 6, colors: 2, unique });
        let level = un::Level::from_u8(level).unwrap_or(un::Level::Easy);
        Unruly { game: un::Game::new(rules, level, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Unruly> {
        un::Game::load(data).map(|game| Unruly { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u8 {
        self.game.rules().w as u8
    }
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u8 {
        self.game.rules().h as u8
    }
    #[wasm_bindgen(getter)]
    pub fn colors(&self) -> u8 {
        self.game.rules().colors as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    pub fn givens(&self) -> Vec<u8> {
        self.game.puzzle().givens.clone()
    }
    pub fn board(&self) -> Vec<u8> {
        self.game.board().to_vec()
    }
    /// Squares that break a rule together.
    pub fn clashes(&self) -> Vec<u32> {
        indices(self.game.clashes())
    }
    /// Squares whose color isn't the solution's.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    /// Give squares a color, or empty them with 0, as one move.
    pub fn fill(&mut self, squares: &[u32], color: u8) -> bool {
        self.game.fill(&cells(squares), color)
    }
    /// `fill` in place of the last move.
    pub fn refill(&mut self, squares: &[u32], color: u8) -> bool {
        self.game.refill(&cells(squares), color)
    }
    #[wasm_bindgen(js_name = clearMistakes)]
    pub fn clear_mistakes(&mut self) -> bool {
        self.game.clear_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next square, or undefined if solved or a square is wrong. As
    /// the square, its color, the reason, 0 or 1 plus the line it comes from
    /// (rows, then columns), then the filled squares it follows from.
    /// Reasons: 0 neighbors, 1 lines full of the other colors, 2 needed in every
    /// square left, 3 would match another line, 4 the line couldn't be finished,
    /// with one of a color left, 5 the same with two left.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|un::Hint { step, support }| {
            let line = step.line.map_or(0, |l| l as u32 + 1);
            let head = [step.cell as u32, step.color as u32, step.reason as u32, line];
            head.into_iter().chain(indices(support)).collect()
        })
    }
}

/// Squares are in reading order, and lines are rows, then columns. Marks: 0
/// undecided, 1 crossed out, 2 staying.
#[wasm_bindgen]
pub struct Whittle {
    game: wh::Game,
}

#[wasm_bindgen]
impl Whittle {
    /// `op`: 0 add, 1 multiply. `size` is 5 to 8, and `top` the highest number,
    /// 9 to 19, or to 12 when multiplying. Anything else gets 5 and 9. `level`:
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(op: u8, size: u8, top: u8, level: u8, seed_hi: u32, seed_lo: u32) -> Whittle {
        let op = wh::Op::from_u8(op).unwrap_or(wh::Op::Add);
        let level = wh::Level::from_u8(level).unwrap_or(wh::Level::Easy);
        let seed = seed(seed_hi, seed_lo);
        let game = wh::Game::new(op, size as usize, top as usize, level, seed).or_else(|| wh::Game::new(op, 5, 9, level, seed));
        Whittle { game: game.expect("5 and 9 are in range") }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Whittle> {
        wh::Game::load(data).map(|game| Whittle { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    /// 0 add, 1 multiply.
    #[wasm_bindgen(getter)]
    pub fn op(&self) -> u8 {
        self.game.grid().op as u8
    }
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> u8 {
        self.game.grid().size as u8
    }
    /// The highest number a square can have.
    #[wasm_bindgen(getter)]
    pub fn top(&self) -> u8 {
        self.game.puzzle().top as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    pub fn numbers(&self) -> Vec<u8> {
        self.game.grid().numbers.clone()
    }
    /// What each line has to make.
    pub fn totals(&self) -> Vec<u32> {
        self.game.grid().totals.clone()
    }
    /// What each line makes, without the numbers crossed out.
    pub fn current(&self) -> Vec<u32> {
        self.game.current()
    }
    pub fn marks(&self) -> Vec<u8> {
        self.game.marks().to_vec()
    }
    /// Lines with so much crossed out that what's left is under their total.
    pub fn clashes(&self) -> Vec<u32> {
        indices(self.game.clashes())
    }
    /// Squares marked the other way in the solution.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    /// Give squares a mark, or clear them with 0, as one move.
    pub fn mark(&mut self, squares: &[u32], mark: u8) -> bool {
        self.game.mark(&cells(squares), mark)
    }
    /// `mark` in place of the last move.
    pub fn remark(&mut self, squares: &[u32], mark: u8) -> bool {
        self.game.remark(&cells(squares), mark)
    }
    #[wasm_bindgen(js_name = clearMistakes)]
    pub fn clear_mistakes(&mut self) -> bool {
        self.game.clear_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next step, or undefined if solved or a square is wrong. As
    /// the mark, the reason, the line it comes from, then the squares.
    /// Reasons: 0 the rest of the line goes one way, 1 a number can't fit, 2
    /// every combination of the few left agrees, 3 the same with more left.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|step| {
            let head = [step.mark as u32, step.reason as u32, step.line as u32];
            head.into_iter().chain(indices(step.cells)).collect()
        })
    }
}

/// Squares are in reading order. On the board, 0 is empty, 1 a bulb, and 2 marked as having none.
#[wasm_bindgen]
pub struct LightUp {
    game: lu::Game,
}

#[wasm_bindgen]
impl LightUp {
    /// Sides are 3 to 16. Anything else gets a 7 by 7 board. `level`: 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u8, height: u8, level: u8, seed_hi: u32, seed_lo: u32) -> LightUp {
        let level = lu::Level::from_u8(level).unwrap_or(lu::Level::Easy);
        let seed = seed(seed_hi, seed_lo);
        let game = lu::Game::new(width as usize, height as usize, level, seed).or_else(|| lu::Game::new(7, 7, level, seed));
        LightUp { game: game.expect("7 by 7 is in range") }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<LightUp> {
        lu::Game::load(data).map(|game| LightUp { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u8 {
        self.game.grid().w as u8
    }
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u8 {
        self.game.grid().h as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// 0 for an open square, 1 for a plain wall, and 2 more than its number for any other.
    pub fn walls(&self) -> Vec<u8> {
        self.game.grid().squares.iter().map(|&s| lu::game::code(s)).collect()
    }
    pub fn board(&self) -> Vec<u8> {
        self.game.board().to_vec()
    }
    /// Squares with light on them.
    pub fn lit(&self) -> Vec<u32> {
        indices(self.game.lit())
    }
    /// Numbers that have their bulbs. A 0 also needs every square around it lit or marked.
    pub fn done(&self) -> Vec<u32> {
        indices(self.game.done())
    }
    /// Bulbs that shine on each other, and numbers with too many bulbs or too few squares left.
    pub fn clashes(&self) -> Vec<u32> {
        let lu::Clashes { bulbs, numbers } = self.game.clashes();
        indices([bulbs, numbers].concat())
    }
    /// Bulbs in the wrong place, and marks where one goes.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    /// Put a bulb or a mark in squares, or empty them, as one move.
    pub fn fill(&mut self, squares: &[u32], what: u8) -> bool {
        self.game.fill(&cells(squares), what)
    }
    /// `fill` in place of the last move.
    pub fn refill(&mut self, squares: &[u32], what: u8) -> bool {
        self.game.refill(&cells(squares), what)
    }
    #[wasm_bindgen(js_name = clearMistakes)]
    pub fn clear_mistakes(&mut self) -> bool {
        self.game.clear_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the squares that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the squares that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next step, or undefined if solved or a square is wrong. As the reason, what
    /// goes in its squares, 0 or 1 plus the dark square it follows from, how many numbers it
    /// follows from, those numbers, then its squares.
    /// Reasons: 0 a number needs every square left, 1 only one place can light a square,
    /// 2 a number has its bulbs, 3 a bulb's light would leave a number short or a square dark,
    /// 4 finishing the first number would, 5 two that share squares.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|step| {
            let dark = step.dark.map_or(0, |c| c as u32 + 1);
            let head = [step.reason as u32, step.what as u32, dark, step.numbers.len() as u32];
            head.into_iter().chain(indices(step.numbers)).chain(indices(step.squares)).collect()
        })
    }
}

/// Tiles are numbered from 0, in the same order throughout. Positions count half tiles.
#[wasm_bindgen]
pub struct Mahjong {
    game: mj::Game,
}

/// Each tile's x, y, and layer.
fn spots(spots: &[mj::Spot]) -> Vec<u8> {
    spots.iter().flat_map(|s| [s.x, s.y, s.z]).collect()
}

#[wasm_bindgen]
impl Mahjong {
    /// `shape` is its place in `shapes()`; past the end is the first. `level`: 0 easy, 1 medium,
    /// 2 hard, or the lowest the shape can have if that's higher.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: usize, level: u8, seed_hi: u32, seed_lo: u32) -> Mahjong {
        let level = mj::Level::from_u8(level).unwrap_or(mj::Level::Easy);
        let shape = mj::shapes().get(shape).unwrap_or(&mj::shapes()[0]);
        Mahjong { game: mj::Game::new(shape, level, seed(seed_hi, seed_lo)) }
    }

    /// The names of the shapes to choose from.
    pub fn shapes() -> Vec<String> {
        mj::shapes().iter().map(|s| s.name.clone()).collect()
    }
    /// Where a shape's tiles are, as `spots` gives them.
    #[wasm_bindgen(js_name = shapeSpots)]
    pub fn shape_spots(shape: usize) -> Vec<u8> {
        mj::shapes().get(shape).map_or(Vec::new(), |s| spots(&s.spots))
    }
    /// The easiest level a shape can have.
    #[wasm_bindgen(js_name = lowestLevel)]
    pub fn lowest_level(shape: usize) -> u8 {
        mj::shapes().get(shape).map_or(0, |s| mj::Level::lowest(s.spots.len()) as u8)
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Mahjong> {
        mj::Game::load(data).map(|game| Mahjong { game })
    }
    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    /// Its place in `shapes()`, or undefined if it's no longer one of them.
    #[wasm_bindgen(getter)]
    pub fn shape(&self) -> Option<usize> {
        self.game.shape()
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level() as u8
    }
    #[wasm_bindgen(getter)]
    pub fn won(&self) -> bool {
        self.game.won()
    }
    /// Tiles are left, and no two of them can go.
    #[wasm_bindgen(getter)]
    pub fn stuck(&self) -> bool {
        self.game.stuck()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Each tile's x, y, and layer, whether or not it's still there.
    pub fn spots(&self) -> Vec<u8> {
        spots(self.game.spots())
    }
    /// 0 to 8 are characters, 9 to 17 dots, 18 to 26 bamboo, 27 to 30 winds, 31 to 33 dragons,
    /// 34 to 37 flowers, and 38 to 41 seasons.
    pub fn faces(&self) -> Vec<u8> {
        self.game.faces().to_vec()
    }
    /// The tiles still there.
    pub fn left(&self) -> Vec<u32> {
        indices(self.game.left().iter().collect())
    }
    /// The tiles that can go, given a match. (`free` is what releases the memory.)
    #[wasm_bindgen(js_name = freeTiles)]
    pub fn free_tiles(&self) -> Vec<u32> {
        indices(self.game.free().iter().collect())
    }

    /// Take away two free tiles that match.
    pub fn play(&mut self, a: usize, b: usize) -> bool {
        self.game.play(a, b)
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Go back to about the latest point the goal can be reached from.
    pub fn rewind(&mut self) -> bool {
        self.game.rewind()
    }
    /// Two tiles to take that leave a board that clears, or undefined if there's no way to clear it.
    pub fn hint(&mut self) -> Option<Vec<u32>> {
        self.game.hint().map(|p| indices(p.tiles().to_vec()))
    }
}

#[wasm_bindgen]
pub struct Loopy {
    game: lp::Game,
}

/// `kind` is a board type, in the core's order. `size` is 0 to 2. A `tall` board suits a tall
/// screen. `patch` is where to cut it from, for a pattern that never repeats.
fn loopy_shape(kind: u8, size: u8, tall: bool, patch: u16) -> lp::Shape {
    lp::Shape::sized(lp::Kind::from_u8(kind).unwrap_or(lp::Kind::Squares), size as usize, tall, patch)
}

#[wasm_bindgen]
impl Loopy {
    /// `level`: 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: u8, size: u8, tall: bool, level: u8, seed_hi: u32, seed_lo: u32) -> Loopy {
        let level = lp::Level::from_u8(level).unwrap_or(lp::Level::Easy);
        let seed = seed(seed_hi, seed_lo);
        let game = lp::Game::new(loopy_shape(kind, size, tall, seed as u16), level, seed);
        Loopy { game: game.expect("every size on offer is in range") }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Loopy> {
        lp::Game::load(data).map(|game| Loopy { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    /// A small board of a type, for its picture: each edge as x and y, twice.
    pub fn picture(kind: u8) -> Vec<f32> {
        let Some(grid) = lp::Grid::new(loopy_shape(kind, 0, true, 0)) else { return Vec::new() };
        let ends = grid.edges.iter().flat_map(|e| e.dots).map(|d| grid.dots[d].at);
        ends.flat_map(|at| [at.x as f32, at.y as f32]).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> u8 {
        self.game.grid().shape.kind as u8
    }
    /// 0 to 2.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> u8 {
        self.game.grid().shape.size().unwrap_or(0) as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Each dot's x and y. The shortest edges are about 1 long.
    pub fn dots(&self) -> Vec<f32> {
        self.game.grid().dots.iter().flat_map(|d| [d.at.x as f32, d.at.y as f32]).collect()
    }
    /// Each edge's two dots, then the faces on either side. Off the board is one more face,
    /// after the rest.
    pub fn edges(&self) -> Vec<u32> {
        indices(self.game.grid().edges.iter().flat_map(|e| [e.dots[0], e.dots[1], e.faces[0], e.faces[1]]).collect())
    }
    /// Each face's number of dots, then the dots.
    pub fn faces(&self) -> Vec<u32> {
        indices(self.game.grid().faces.iter().flat_map(|f| std::iter::once(f.dots.len()).chain(f.dots.iter().copied())).collect())
    }
    /// Where each face's number goes, as x and y, and how far that is from the nearest edge.
    pub fn middles(&self) -> Vec<f32> {
        self.game.grid().faces.iter().flat_map(|f| [f.middle.x as f32, f.middle.y as f32, f.room as f32]).collect()
    }
    /// Each face's number, or 255 for none.
    pub fn clues(&self) -> Vec<u8> {
        self.game.puzzle().clues.iter().map(|c| c.unwrap_or(255)).collect()
    }
    /// Each edge: 0 undecided, 1 drawn, 2 ruled out.
    pub fn board(&self) -> Vec<u8> {
        self.game.board().to_vec()
    }
    /// What breaks a rule: how many faces, the faces, how many dots, the dots, then the edges
    /// of loops that leave something out.
    pub fn clashes(&self) -> Vec<u32> {
        let lp::Clashes { faces, dots, edges } = self.game.clashes();
        indices([vec![faces.len()], faces, vec![dots.len()], dots, edges].concat())
    }
    /// Edges that are drawn or ruled out, and shouldn't be.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    /// Draw edges, rule them out, or clear them, as one move.
    pub fn fill(&mut self, edges: &[u32], what: u8) -> bool {
        self.game.fill(&cells(edges), what)
    }
    /// `fill` in place of the last move.
    pub fn refill(&mut self, edges: &[u32], what: u8) -> bool {
        self.game.refill(&cells(edges), what)
    }
    #[wasm_bindgen(js_name = clearMistakes)]
    pub fn clear_mistakes(&mut self) -> bool {
        self.game.clear_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the edges that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the edges that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next step, or undefined if solved or an edge is wrong. As the reason, what
    /// the edges have to be, 0 or 1 plus the dot it's about, how many edges, the edges, then
    /// the faces it follows from. Reasons: 0 a number that's settled, 1 a dot that is, 2 would
    /// close the loop early, 3 around one number, 4 around numbers that touch, 5 inside and
    /// outside the loop, 6 around any number of them.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|step| {
            // Around one number, some may be drawn and others ruled out. One kind at a time.
            let what = step.edges[0].1;
            let edges: Vec<usize> = step.edges.iter().filter(|e| e.1 == what).map(|e| e.0).collect();
            let head = vec![step.reason as usize, what as usize, step.dot.map_or(0, |d| d + 1), edges.len()];
            indices([head, edges, step.faces].concat())
        })
    }
}

/// Lengths are in cells, from the field's top left corner. `upright` is for a wall
/// that goes up and down, and `slack` is how far off an open cell the spot can be.
#[wasm_bindgen]
pub struct Corral {
    game: co::Game,
}

#[wasm_bindgen]
impl Corral {
    /// Levels are 0 to 2, and there can be 1 to 10 balls.
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, balls: u8, seed_hi: u32, seed_lo: u32) -> Corral {
        Corral { game: co::Game::new(level, balls, seed(seed_hi, seed_lo)) }
    }
    /// Restore from `save` output; undefined if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Corral> {
        co::Game::load(data).map(|game| Corral { game })
    }
    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }
    pub fn restart(&mut self) {
        self.game.restart();
    }

    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level()
    }
    #[wasm_bindgen(getter)]
    pub fn lives(&self) -> u8 {
        self.game.lives()
    }
    /// How much of the field is closed off, and how much it takes to finish, in percent.
    #[wasm_bindgen(getter)]
    pub fn percent(&self) -> u32 {
        self.game.percent()
    }
    #[wasm_bindgen(getter)]
    pub fn goal(&self) -> u32 {
        self.game.rules().goal
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter)]
    pub fn over(&self) -> bool {
        self.game.over()
    }
    /// Whether starting this board over would lose anything.
    #[wasm_bindgen(getter)]
    pub fn started(&self) -> bool {
        self.game.started()
    }
    /// How many balls there are.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> u8 {
        self.game.balls().len() as u8
    }

    /// Row by row: 0 is open, 1 a wall, and 2 filled.
    pub fn cells(&self) -> Vec<u8> {
        self.game.cells().iter().map(|&c| c as u8).collect()
    }
    /// x and y of the middle of each ball.
    pub fn balls(&self) -> Vec<f64> {
        self.game.balls().flat_map(|(x, y)| [x, y]).collect()
    }
    /// The halves of a wall that isn't finished, left or upper one first, in fives: 1 if it
    /// has got to its end or 0, then its left, top, right, and bottom.
    pub fn growing(&self) -> Vec<f64> {
        self.game.growing().flat_map(|(done, [l, t, r, b])| [done as u8 as f64, l, t, r, b]).collect()
    }
    /// Where a wall from here would go: the column or row it's in, the side both halves
    /// grow from, and where they stop. Empty if there's no room for one.
    pub fn aim(&self, x: f64, y: f64, upright: bool, slack: f64) -> Vec<u8> {
        self.game.aim(x, y, upright, slack).map_or(Vec::new(), |a| vec![a.line, a.split, a.from, a.to])
    }
    pub fn build(&mut self, x: f64, y: f64, upright: bool, slack: f64) -> bool {
        self.game.build(x, y, upright, slack)
    }
    /// Let time pass. Returns what happened, in order: 0 when the wall broke, 1 when it was
    /// finished, and 2 when an area filled in.
    pub fn advance(&mut self, seconds: f64) -> Vec<u8> {
        let number = |e| match e {
            co::Event::Broke => 0,
            co::Event::Built => 1,
            co::Event::Filled => 2,
        };
        self.game.advance(seconds).into_iter().map(number).collect()
    }
}

#[wasm_bindgen]
pub struct Bridges {
    game: br::Game,
}

#[wasm_bindgen]
impl Bridges {
    /// Sides are 5 to 16. Anything else gets a 7 by 7 board. `level`: 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u8, height: u8, level: u8, seed_hi: u32, seed_lo: u32) -> Bridges {
        let level = br::Level::from_u8(level).unwrap_or(br::Level::Easy);
        let seed = seed(seed_hi, seed_lo);
        let game = br::Game::new(width as usize, height as usize, level, seed).or_else(|| br::Game::new(7, 7, level, seed));
        Bridges { game: game.expect("7 by 7 is in range") }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Bridges> {
        br::Game::load(data).map(|game| Bridges { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u8 {
        self.game.grid().w as u8
    }
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u8 {
        self.game.grid().h as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Each island's column, row, and number.
    pub fn islands(&self) -> Vec<u8> {
        self.game.grid().islands.iter().flat_map(|i| [i.x as u8, i.y as u8, i.number]).collect()
    }
    /// Each pair of islands that could be joined, left or upper one first, and the most bridges
    /// they could have.
    pub fn ways(&self) -> Vec<u8> {
        self.game.grid().ways.iter().flat_map(|w| [w.ends[0] as u8, w.ends[1] as u8, w.most]).collect()
    }
    /// The ways that can't be used along with this one.
    pub fn crosses(&self, way: u32) -> Vec<u32> {
        self.game.grid().ways.get(way as usize).map_or(Vec::new(), |w| indices(w.crosses.clone()))
    }
    /// Each way: 0 to 2 bridges, or 3 if it's marked as having none.
    pub fn board(&self) -> Vec<u8> {
        self.game.board().to_vec()
    }
    /// Ways that a bridge crosses.
    pub fn blocked(&self) -> Vec<u32> {
        indices(self.game.blocked())
    }
    /// What breaks a rule: how many islands have a number that can't be right, those islands,
    /// then the islands in groups that are cut off.
    pub fn clashes(&self) -> Vec<u32> {
        let br::Clashes { islands, cut_off } = self.game.clashes();
        indices([vec![islands.len()], islands, cut_off].concat())
    }
    /// Ways with too many bridges, or marked as having none when they need some.
    pub fn mistakes(&self) -> Vec<u32> {
        indices(self.game.mistakes())
    }

    /// Put these on these ways, as one move. Does nothing if bridges would cross.
    pub fn fill(&mut self, ways: &[u32], what: &[u8]) -> bool {
        self.game.fill(&pairs(ways, what))
    }
    /// `fill` in place of the last move.
    pub fn refill(&mut self, ways: &[u32], what: &[u8]) -> bool {
        self.game.refill(&pairs(ways, what))
    }
    #[wasm_bindgen(js_name = clearMistakes)]
    pub fn clear_mistakes(&mut self) -> bool {
        self.game.clear_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// Returns the ways that changed.
    pub fn undo(&mut self) -> Vec<u32> {
        indices(self.game.undo())
    }
    /// Returns the ways that changed.
    pub fn redo(&mut self) -> Vec<u32> {
        indices(self.game.redo())
    }

    /// The easiest next step, or undefined if solved or a way is wrong. As the reason, how many
    /// ways, each way with what goes on it, how many islands it follows from, those islands, then
    /// the ones that would be cut off. Reasons: 0 an island needs them, 1 a group's only way
    /// out, 2 an island would be cut off without them, 3 by way of other islands.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|step| {
            let ways = step.ways.iter().flat_map(|&(k, n)| [k, n as usize]).collect();
            let group = step.group.iter().collect();
            indices([vec![step.reason as usize, step.ways.len()], ways, vec![step.islands.len()], step.islands, group].concat())
        })
    }
}

fn pairs(ways: &[u32], what: &[u8]) -> Vec<(usize, u8)> {
    ways.iter().map(|&k| k as usize).zip(what.iter().copied()).collect()
}

#[wasm_bindgen]
pub struct Galaxies {
    game: ga::Game,
}

#[wasm_bindgen]
impl Galaxies {
    /// Sides are 5 to 14. Anything else gets a 7 by 7 board. `level`: 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u8, height: u8, level: u8, seed_hi: u32, seed_lo: u32) -> Galaxies {
        let level = ga::Level::from_u8(level).unwrap_or(ga::Level::Easy);
        let seed = seed(seed_hi, seed_lo);
        let game = ga::Game::new(width as usize, height as usize, level, seed).or_else(|| ga::Game::new(7, 7, level, seed));
        Galaxies { game: game.expect("7 by 7 is in range") }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Galaxies> {
        ga::Game::load(data).map(|game| Galaxies { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u8 {
        self.game.grid().w as u8
    }
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u8 {
        self.game.grid().h as u8
    }
    /// 0 easy, 1 medium, 2 hard.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.puzzle().level as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    /// Draw the lines that follow from what's claimed. Off at first, and not saved.
    #[wasm_bindgen(js_name = setAuto)]
    pub fn set_auto(&mut self, on: bool) {
        self.game.set_auto(on);
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// Where each dot is, across and down, in half squares.
    pub fn dots(&self) -> Vec<u8> {
        self.game.grid().dots.iter().flat_map(|&(x, y)| [x as u8, y as u8]).collect()
    }
    /// The squares on either side of each edge inside the board, left or upper one first.
    pub fn edges(&self) -> Vec<u32> {
        indices(self.game.grid().edges.concat())
    }
    /// The dot each square is claimed for, or 255.
    pub fn claims(&self) -> Vec<u8> {
        self.game.board().owner.clone()
    }
    /// The dot that touches each square, or claimed it, or has it closed off by lines, or 255.
    pub fn owners(&self) -> Vec<u8> {
        self.game.owners()
    }
    /// Which edges have a line, whether it was drawn or follows from what's claimed.
    pub fn lines(&self) -> Vec<u8> {
        self.game.lines().into_iter().map(u8::from).collect()
    }
    /// Which dots have their whole galaxy.
    pub fn finished(&self) -> Vec<u8> {
        self.game.finished().into_iter().map(u8::from).collect()
    }
    /// Which edges can't be changed, since whether there's a line follows from the squares.
    pub fn settled(&self) -> Vec<u8> {
        self.game.settled().into_iter().map(u8::from).collect()
    }
    /// Each note in a square that isn't taken: the square, then the dot.
    pub fn notes(&self) -> Vec<u32> {
        indices(self.game.notes().into_iter().flat_map(|(c, i)| [c, i]).collect())
    }
    /// What breaks a rule: how many squares, those squares, then edges.
    pub fn clashes(&self) -> Vec<u32> {
        marked(self.game.clashes())
    }
    /// What's wrong, in the same form.
    pub fn mistakes(&self) -> Vec<u32> {
        marked(self.game.mistakes())
    }

    /// Claim these squares and their opposites, apart from any that the dot can't have.
    /// `again` puts this in place of the last move, for a drag that's still going. Returns whether
    /// it now stands as a move.
    pub fn claim(&mut self, dot: u32, squares: &[u32], again: bool) -> bool {
        self.game.claim(dot as usize, &sizes(squares), again)
    }
    /// Let go of these squares and their opposites.
    pub fn clear(&mut self, squares: &[u32], join: bool) -> bool {
        self.game.clear(&sizes(squares), join)
    }
    /// Draw lines on these edges, or take them away. Where it's `settled`, nothing changes.
    pub fn draw(&mut self, edges: &[u32], on: bool, join: bool) -> bool {
        self.game.draw(&sizes(edges), on, join)
    }
    /// Note that a square and its opposite might belong to a dot, or take that away.
    pub fn note(&mut self, square: u32, dot: u32) -> bool {
        self.game.note(square as usize, dot as usize)
    }
    /// Move a note to another square, or take it away if it can't go there.
    #[wasm_bindgen(js_name = moveNote)]
    pub fn move_note(&mut self, from: u32, to: u32, dot: u32) -> bool {
        self.game.move_note(from as usize, to as usize, dot as usize)
    }
    /// Take away all of a square's notes, and the same ones in their opposites.
    #[wasm_bindgen(js_name = clearNotes)]
    pub fn clear_notes(&mut self, square: u32, join: bool) -> bool {
        self.game.clear_notes(square as usize, join)
    }
    #[wasm_bindgen(js_name = clearMistakes)]
    pub fn clear_mistakes(&mut self) -> bool {
        self.game.clear_mistakes()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }

    /// The easiest next step, or undefined if solved or something is wrong. As the reason, the
    /// square, its dot, then the squares that show it. Reasons: 0 no other dot has a free
    /// opposite, 1 no other can get in from beside it, 2 no other can reach it, 3 the only way to
    /// a square the dot already has, 4 any other dot would leave a square out.
    pub fn hint(&self) -> Option<Vec<u32>> {
        self.game.hint().map(|step| indices([vec![step.reason as usize, step.square, step.dot], step.because].concat()))
    }
}

fn marked(ga::Marked { squares, edges }: ga::Marked) -> Vec<u32> {
    indices([vec![squares.len()], squares, edges].concat())
}

fn sizes(from: &[u32]) -> Vec<usize> {
    from.iter().map(|&n| n as usize).collect()
}

use dally_shimmy as sh;

#[wasm_bindgen]
pub struct Shimmy {
    game: sh::Game,
}

#[wasm_bindgen]
impl Shimmy {
    /// `size`: 0 small, 1 medium, 2 large. `level`: 0 easy, 1 medium, 2 hard, 3 expert.
    #[wasm_bindgen(constructor)]
    pub fn new(size: u8, level: u8, seed_hi: u32, seed_lo: u32) -> Shimmy {
        let size = sh::Size::from_u8(size).unwrap_or(sh::Size::Medium);
        let level = sh::Level::from_u8(level).unwrap_or(sh::Level::Easy);
        Shimmy { game: sh::Game::new(size, level, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Shimmy> {
        sh::Game::load(data).map(|game| Shimmy { game })
    }

    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn size(&self) -> u8 {
        self.game.size() as u8
    }
    /// The tray's squares across and down, the main block's, the first column of the opening, and
    /// the square the main block is on once it's out.
    pub fn tray(&self) -> Vec<u8> {
        let tray = self.game.tray();
        [tray.size.0, tray.size.1, tray.main.0, tray.main.1, tray.opening, tray.out()].map(|n| n as u8).to_vec()
    }
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level() as u8
    }
    #[wasm_bindgen(getter)]
    pub fn solved(&self) -> bool {
        self.game.solved()
    }
    #[wasm_bindgen(getter)]
    pub fn moves(&self) -> u32 {
        self.game.moves()
    }
    /// The fewest moves that solve it from the start, going out included.
    #[wasm_bindgen(getter)]
    pub fn fewest(&self) -> u32 {
        self.game.fewest() as u32
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// The kind of each block: 0 small, 1 tall, 2 wide, 3 the main one.
    pub fn kinds(&self) -> Vec<u8> {
        self.game.kinds().iter().map(|&k| k as u8).collect()
    }
    /// The square at the top left of each block.
    pub fn places(&self) -> Vec<u8> {
        self.game.places().to_vec()
    }
    /// Everywhere a block can go in one move, nearest first, starting with where it is. Each is
    /// its square, then which of these comes before it on the way there. The main block can also go out
    /// through the opening, but only straight down.
    pub fn slides(&self, block: u32) -> Vec<u8> {
        let slides = self.game.slides(block as usize);
        slides.iter().flat_map(|s| s.stops()).flat_map(|(at, from)| [at as u8, from as u8]).collect()
    }

    /// Slide a block to a place it can get to. Sliding the same one again is part of the same move.
    pub fn slide(&mut self, block: u32, to: u8) -> bool {
        self.game.slide(block as usize, to as usize)
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }

    /// The next move on a shortest way out, as a block and the square it goes to, or undefined once
    /// it's solved.
    pub fn hint(&self) -> Option<Vec<u8>> {
        self.game.hint().map(|(block, to)| vec![block as u8, to as u8])
    }
}

use dally_tumble as tb;

/// Squares are numbered up each column in turn, from the bottom left.
#[wasm_bindgen]
pub struct Tumble {
    game: tb::Game,
}

impl Tumble {
    fn spot(&self, square: u8) -> tb::Spot {
        let rows = self.rows();
        tb::Spot { x: square / rows, y: square % rows }
    }
    fn square(&self, at: tb::Spot) -> u8 {
        at.x * self.rows() + at.y
    }
}

#[wasm_bindgen]
impl Tumble {
    /// `level`: 0 easy, 1 medium, 2 hard. If it's `endless`, nothing is covered.
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, endless: bool, seed_hi: u32, seed_lo: u32) -> Tumble {
        let level = tb::Level::from_u8(level).unwrap_or(tb::Level::Easy);
        let make = if endless { tb::Game::endless } else { tb::Game::new };
        Tumble { game: make(level, seed(seed_hi, seed_lo)) }
    }
    #[wasm_bindgen(getter)]
    pub fn endless(&self) -> bool {
        self.game.is_endless()
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Tumble> {
        tb::Game::load(data).map(|game| Tumble { game })
    }
    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.level() as u8
    }
    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> u8 {
        self.game.level().size().0 as u8
    }
    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> u8 {
        self.game.level().size().1 as u8
    }
    #[wasm_bindgen(getter)]
    pub fn won(&self) -> bool {
        self.game.won()
    }
    /// It isn't won, and no swap does anything.
    #[wasm_bindgen(getter)]
    pub fn lost(&self) -> bool {
        self.game.lost()
    }
    #[wasm_bindgen(getter)]
    pub fn points(&self) -> u32 {
        self.game.board().points()
    }
    /// How many layers there were over the board to begin with. 0 if it's endless.
    #[wasm_bindgen(getter, js_name = coveredAtFirst)]
    pub fn covered_at_first(&self) -> u32 {
        self.game.covered_at_first()
    }
    /// How many layers are over each square, up to 2.
    pub fn covers(&self) -> Vec<u8> {
        (0..self.columns() * self.rows()).map(|i| self.game.board().layers(self.spot(i))).collect()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// The tile on each square, or 0 for none: its color from 1, plus 8 times its power-up. Those are
    /// 1 for a row, 2 for a column, 3 for a burst, and 4 for a prism, which has 7 for a color.
    pub fn board(&self) -> Vec<u8> {
        let board = self.game.board();
        (0..self.columns() * self.rows())
            .map(|i| board.color(self.spot(i)) + 8 * board.power(self.spot(i)).map_or(0, |p| p as u8))
            .collect()
    }
    /// Each step of a swap, as six lists and the points it makes. Each list starts with how many are
    /// in it: squares that clear, tiles a prism turns into power-ups first, power-ups that go off,
    /// power-ups made, tiles that drop in once the rest have fallen, and squares that lose a layer. All but
    /// the first are pairs of a square and a power-up, a color, or how many layers it has left. Empty if the swap isn't allowed.
    pub fn chain(&self, a: u8, b: u8) -> Vec<u32> {
        let mut out = Vec::new();
        for step in self.game.chain(self.spot(a), self.spot(b)) {
            let square = |at| self.square(at) as u32;
            out.push(step.gone.len() as u32);
            out.extend(step.gone.iter().map(|&at| square(at)));
            for powers in [&step.turned, &step.fired, &step.made] {
                out.push(powers.len() as u32);
                out.extend(powers.iter().flat_map(|&(at, power)| [square(at), power as u32]));
            }
            out.push(step.new.len() as u32);
            out.extend(step.new.iter().flat_map(|&(at, color)| [square(at), color as u32]));
            out.push(step.uncovered.len() as u32);
            out.extend(step.uncovered.iter().flat_map(|&(at, left)| [square(at), left as u32]));
            out.push(step.points);
        }
        out
    }

    /// Trade two neighbors, if that does something.
    pub fn swap(&mut self, a: u8, b: u8) -> bool {
        self.game.swap(self.spot(a), self.spot(b))
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    /// The best two squares to trade, or undefined if it's over.
    pub fn hint(&self) -> Option<Vec<u8>> {
        self.game.hint().map(|swap| vec![self.square(swap.at), self.square(swap.other())])
    }
}

fn side(right: bool) -> pb::Side {
    if right { pb::Side::Right } else { pb::Side::Left }
}

/// Lengths are in tenths of the table's width, and angles in degrees, clockwise from the right.
#[wasm_bindgen]
pub struct Pinball {
    game: pb::Game,
    /// What's asked about a table is about the little machine on it.
    small: bool,
}

#[wasm_bindgen]
impl Pinball {
    #[wasm_bindgen(constructor)]
    pub fn new(table: usize, seed_hi: u32, seed_lo: u32) -> Pinball {
        Pinball { game: pb::Game::new(table, seed(seed_hi, seed_lo)), small: false }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Pinball> {
        pb::Game::load(data).map(|game| Pinball { game, small: false })
    }
    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    fn seen(&self) -> &pb::Game {
        self.game.small().filter(|_| self.small).unwrap_or(&self.game)
    }
    /// Ask about the little machine on the table from now on, or the table itself. False if there isn't one.
    pub fn look(&mut self, small: bool) -> bool {
        self.small = small && self.game.small().is_some();
        self.small == small
    }
    /// The ball is in the little machine.
    #[wasm_bindgen(getter)]
    pub fn inside(&self) -> bool {
        self.game.inside()
    }
    /// There's a way into the little machine.
    #[wasm_bindgen(getter)]
    pub fn open(&self) -> bool {
        self.seen().open()
    }
    /// The little machine: its top left corner, its size, and the middle of the way in. Empty if there isn't one.
    pub fn machine(&self) -> Vec<f64> {
        self.seen().table().machine.map_or(Vec::new(), |m| vec![m.at.0, m.at.1, m.size, m.door])
    }

    /// Two points for each straight wall.
    pub fn lines(&self) -> Vec<f64> {
        let line = |w: &pb::Shape| match *w {
            pb::Shape::Line(a, b) => Some([a.0, a.1, b.0, b.1]),
            pb::Shape::Arc(..) => None,
        };
        self.seen().table().walls.iter().filter_map(line).flatten().collect()
    }
    /// The middle, radius, start, and end of each round one.
    pub fn arcs(&self) -> Vec<f64> {
        let arc = |w: &pb::Shape| match *w {
            pb::Shape::Arc(c, r, from, to) => Some([c.0, c.1, r, from, to]),
            pb::Shape::Line(..) => None,
        };
        self.seen().table().walls.iter().filter_map(arc).flatten().collect()
    }
    /// Two points for each gate.
    pub fn gates(&self) -> Vec<f64> {
        self.seen().table().gates.iter().flat_map(|&(a, b)| [a.0, a.1, b.0, b.1]).collect()
    }
    /// The middle and radius of each bumper.
    pub fn bumpers(&self) -> Vec<f64> {
        rounds(&self.seen().table().bumpers)
    }
    /// The middle and radius of each light.
    pub fn lights(&self) -> Vec<f64> {
        rounds(&self.seen().table().lights)
    }
    /// Two points for each target that goes down.
    pub fn drops(&self) -> Vec<f64> {
        self.seen().table().drops.iter().map(|d| d.line).flat_map(|(a, b)| [a.0, a.1, b.0, b.1]).collect()
    }
    /// What's on the cutting board: each piece of each vegetable, `pieces` to one. The middle of it, half its
    /// length, half its thickness, and how far it's turned, in degrees clockwise.
    pub fn vegs(&self) -> Vec<f64> {
        let each = |v: &pb::Veg| (0..pb::PIECES).flat_map(|i| [v.middle(i).0, v.middle(i).1, v.half(i), v.r, v.turn]).collect::<Vec<_>>();
        self.seen().table().vegs.iter().flat_map(each).collect()
    }
    /// 1 for each of those that's there now.
    pub fn pieces(&self) -> Vec<u8> {
        self.seen().pieces().flat_map(|on| (0..pb::PIECES).map(move |i| on >> i & 1)).collect()
    }
    /// The middle and radius of the geode, if there is one.
    pub fn geode(&self) -> Vec<f64> {
        rounds(self.seen().table().geode.as_slice())
    }
    /// How far it is from whole to open, from 0 to 1.
    #[wasm_bindgen(getter)]
    pub fn cracked(&self) -> f64 {
        self.seen().cracked()
    }
    /// The middle and radius of each pinwheel, and 1 if it goes clockwise or -1 if it doesn't.
    pub fn pinwheels(&self) -> Vec<f64> {
        self.seen().table().pinwheels.iter().flat_map(|p| [p.at.0, p.at.1, p.r, p.way]).collect()
    }
    /// How far around each one is, in degrees clockwise.
    pub fn whirled(&self) -> Vec<f64> {
        self.seen().pinwheels().collect()
    }
    /// How many have been opened.
    #[wasm_bindgen(getter)]
    pub fn opened(&self) -> u8 {
        self.seen().opened()
    }
    /// Where each light in a lane is, and its set.
    pub fn rolls(&self) -> Vec<f64> {
        self.seen().table().rolls.iter().flat_map(|r| [r.at.0, r.at.1, r.set as f64]).collect()
    }
    /// The middle of each hole.
    pub fn holes(&self) -> Vec<f64> {
        self.seen().table().holes.iter().flat_map(|h| [h.at.0, h.at.1]).collect()
    }
    /// How many ramps there are, and the points along the middle of one.
    #[wasm_bindgen(getter)]
    pub fn ramps(&self) -> usize {
        self.seen().table().ramps.len()
    }
    pub fn ramp(&self, which: usize) -> Vec<f64> {
        self.seen().table().ramps.get(which).map_or(Vec::new(), |r| r.path.iter().flat_map(|p| [p.0, p.1]).collect())
    }
    /// Two points for each spinner.
    pub fn spinners(&self) -> Vec<f64> {
        self.seen().table().spinners.iter().flat_map(|&(a, b)| [a.0, a.1, b.0, b.1]).collect()
    }
    /// Two points for each lane.
    pub fn lanes(&self) -> Vec<f64> {
        self.seen().table().lanes.iter().flat_map(|&(a, b)| [a.0, a.1, b.0, b.1]).collect()
    }
    /// The mouth of each bellows.
    pub fn bellows(&self) -> Vec<f64> {
        self.seen().table().bellows.iter().flat_map(|&(x, y)| [x, y]).collect()
    }
    /// The three corners of each sling. The side between the first two kicks.
    pub fn slings(&self) -> Vec<f64> {
        self.seen().table().slings.iter().flat_map(|s| s.0).flat_map(|p| [p.0, p.1]).collect()
    }
    /// Where each flipper turns, and 1 if it's on the right.
    pub fn flippers(&self) -> Vec<f64> {
        let one = |f: &pb::Flipper| [f.at.0, f.at.1, f64::from(u8::from(f.side == pb::Side::Right))];
        self.seen().table().flippers.iter().flat_map(one).collect()
    }

    /// The table's number. 0 is the plain one, 1 is the forge, 2 is the reef, 3 is the
    /// kitchen, 4 is the mine, 5 is the fair, and 6 is the arcade.
    #[wasm_bindgen(getter)]
    pub fn table(&self) -> usize {
        self.game.table_number()
    }
    /// Balls left, counting the one in play.
    #[wasm_bindgen(getter)]
    pub fn balls(&self) -> u8 {
        self.game.balls()
    }
    #[wasm_bindgen(getter)]
    pub fn over(&self) -> bool {
        self.game.over()
    }
    #[wasm_bindgen(getter)]
    pub fn points(&self) -> u32 {
        self.game.tally().points
    }
    #[wasm_bindgen(getter)]
    pub fn best_ball(&self) -> u32 {
        self.game.tally().best_ball
    }
    /// Things hit since the ball was last on a flipper.
    #[wasm_bindgen(getter)]
    pub fn run(&self) -> u32 {
        self.game.tally().run
    }
    #[wasm_bindgen(getter)]
    pub fn best_run(&self) -> u32 {
        self.game.tally().best_run
    }
    /// How many lights have been lit.
    #[wasm_bindgen(getter)]
    pub fn lit(&self) -> u32 {
        self.game.tally().lit
    }
    /// What points are multiplied by, and the share that's left of that.
    #[wasm_bindgen(getter)]
    pub fn times(&self) -> u32 {
        self.game.times()
    }
    #[wasm_bindgen(getter)]
    pub fn heat(&self) -> f64 {
        self.game.heat()
    }
    /// How lit each light is, from 0 to 1.
    pub fn glow(&self) -> Vec<f64> {
        self.seen().lights().collect()
    }
    /// For each bellows, 0 if it's empty, 1 if it's full, and 2 if it's blowing.
    pub fn air(&self) -> Vec<u8> {
        self.seen().bellows().map(|(full, blowing)| if blowing { 2 } else { full.into() }).collect()
    }
    /// How far around each spinner is, in half turns.
    pub fn turned(&self) -> Vec<f64> {
        self.seen().spinners().collect()
    }
    /// 1 for each target that's down.
    pub fn down(&self) -> Vec<u8> {
        self.seen().down().iter().map(|&on| on.into()).collect()
    }
    /// 1 for each light in a lane that's lit.
    pub fn rolled(&self) -> Vec<u8> {
        self.seen().rolled().iter().map(|&on| on.into()).collect()
    }
    /// The table has a tide.
    #[wasm_bindgen(getter)]
    pub fn tidal(&self) -> bool {
        self.seen().table().tide.is_some()
    }
    /// Where the top of the water is. It's past the bottom of the table when the tide is out.
    #[wasm_bindgen(getter)]
    pub fn water(&self) -> f64 {
        self.seen().water()
    }
    /// How many times bumpers have gone up.
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.seen().level()
    }
    /// How many jobs have been finished.
    #[wasm_bindgen(getter)]
    pub fn jobs(&self) -> u32 {
        self.game.tally().jobs
    }
    /// What to do next: the job's place on the table, the step's place in it, how many times it
    /// takes, how many are left, and what: 0 for bumpers, 1 for ramps, 2 for a bank of targets, 3 for
    /// chopping, 4 for the geode, 5 for times around on a pinwheel, 6 for the little machine, and then the holes, in order. Empty if the table has no jobs.
    pub fn task(&self) -> Vec<u32> {
        let goal = |g: pb::Goal| match g {
            pb::Goal::Bumper => 0,
            pb::Goal::Ramp => 1,
            pb::Goal::Bank => 2,
            pb::Goal::Chop => 3,
            pb::Goal::Geode => 4,
            pb::Goal::Pinwheel => 5,
            pb::Goal::Dive => 6,
            pb::Goal::Hole(i) => 7 + i as u32,
        };
        self.game.task().map_or(Vec::new(), |t| vec![t.job as u32, t.step as u32, t.times.into(), t.left.into(), goal(t.goal)])
    }
    /// A ball lost now would come back.
    #[wasm_bindgen(getter)]
    pub fn grace(&self) -> bool {
        self.game.grace()
    }
    /// Nudges ready, counting part of the next.
    #[wasm_bindgen(getter)]
    pub fn nudges(&self) -> f64 {
        self.seen().nudges()
    }

    /// Three numbers for each ball in play: its middle, and then the ramp it's on, which is away from everything
    /// else, or -1 if it's just rolling, -2 if it's in a hole or on its way out of the geode, or -3
    /// if it's on a pinwheel. It's -4 if the ball is in the little machine.
    pub fn balls_at(&self) -> Vec<f64> {
        let held = |b: &pb::InPlay| if b.inside { -4.0 } else if b.sunk { -2.0 } else if b.pinwheel.is_some() { -3.0 } else { -1.0 };
        let one = |b: pb::InPlay| [b.at.0, b.at.1, b.ramp.map_or(held(&b), |i| i as f64)];
        self.seen().in_play().flat_map(one).collect()
    }
    /// The most balls that can be in play at once.
    #[wasm_bindgen(getter)]
    pub fn most(&self) -> usize {
        if self.seen().table().geode.is_some() { pb::game::MOST_IN_PLAY } else { 1 }
    }
    /// The ball is on the plunger.
    #[wasm_bindgen(getter)]
    pub fn waiting(&self) -> bool {
        self.seen().waiting()
    }
    /// Nothing is moving, or about to.
    #[wasm_bindgen(getter)]
    pub fn still(&self) -> bool {
        self.game.still()
    }
    /// How far a side's flippers are above where they rest.
    pub fn raised(&self, right: bool) -> f64 {
        self.seen().raised(side(right))
    }

    /// Hold a side's flippers up, or let them go.
    pub fn flip(&mut self, right: bool, held: bool) {
        self.game.flip(side(right), held);
    }
    /// Let go of the plunger, pulled back this far, from 0 to 1.
    pub fn launch(&mut self, pull: f64) -> bool {
        self.game.launch(pull)
    }

    /// Push the table left with -1, right with 1, and up with 0. False if there's no nudge ready.
    pub fn nudge(&mut self, way: i8) -> bool {
        self.game.nudge(way)
    }

    /// Let this many seconds pass. Returns seven numbers for each thing that happened: what, by
    /// its place in `pb::What`, which one of them on the table, how hard the ball hit it, the
    /// points, where the ball was, and 1 if that was in the little machine.
    pub fn advance(&mut self, seconds: f64) -> Vec<f64> {
        let events = self.game.advance(seconds).into_iter();
        events.flat_map(|e| [f64::from(e.what as u8), e.which as f64, e.hard, e.points.into(), e.at.0, e.at.1, f64::from(u8::from(e.inside))]).collect()
    }
}

fn rounds(all: &[pb::Round]) -> Vec<f64> {
    all.iter().flat_map(|b| [b.at.0, b.at.1, b.r]).collect()
}

/// Hollows are numbered the way stones are sown: 0–5 are the first side's pits and 6 is its store,
/// then 7–12 and 13 are the other side's. Against the computer, the first side is yours.
#[wasm_bindgen]
pub struct Mancala {
    game: mc::Game,
}

/// The hollow it's sown from, how many stones it captures, whether it goes again, and then where
/// each stone lands.
fn mancala_move(m: &mc::game::Move) -> Vec<u8> {
    let head = [m.from as u8, m.sown.captured, m.sown.again.into()];
    head.into_iter().chain(m.path.iter().map(|&h| h as u8)).collect()
}

#[wasm_bindgen]
impl Mancala {
    /// `two`: two people. `level`: 0 easy, 1 medium, 2 hard. `stones`: 3–6 in each pit.
    /// `first`: the side that goes first, 0 or 1.
    #[wasm_bindgen(constructor)]
    pub fn new(two: bool, level: u8, stones: u8, first: u8, seed_hi: u32, seed_lo: u32) -> Mancala {
        let level = mc::Level::from_u8(level).unwrap_or(mc::Level::Easy);
        let settings = mc::Settings { two, level, stones: stones.clamp(3, 6), first: first.min(1).into() };
        Mancala { game: mc::Game::new(settings, seed(seed_hi, seed_lo)) }
    }

    /// Restore from `save()` output. Returns undefined if the data is bad.
    pub fn load(data: &[u8]) -> Option<Mancala> {
        mc::Game::load(data).map(|game| Mancala { game })
    }
    pub fn save(&self) -> Vec<u8> {
        self.game.save()
    }

    #[wasm_bindgen(getter)]
    pub fn two(&self) -> bool {
        self.game.settings().two
    }
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.game.settings().level as u8
    }
    /// In each pit at the start.
    #[wasm_bindgen(getter)]
    pub fn stones(&self) -> u8 {
        self.game.settings().stones
    }
    /// The side that went first.
    #[wasm_bindgen(getter)]
    pub fn first(&self) -> u8 {
        self.game.settings().first as u8
    }
    /// The side whose turn it is, or -1 once the game is over.
    #[wasm_bindgen(getter)]
    pub fn turn(&self) -> i32 {
        self.game.turn().map_or(-1, |side| side as i32)
    }
    /// Whether it's a person's turn.
    #[wasm_bindgen(getter)]
    pub fn yours(&self) -> bool {
        self.game.yours()
    }
    #[wasm_bindgen(getter, js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.game.can_undo()
    }
    #[wasm_bindgen(getter, js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.game.can_redo()
    }

    /// How many stones are in each hollow.
    pub fn hollows(&self) -> Vec<u8> {
        self.game.board().0.to_vec()
    }
    /// The last move: the hollow it was sown from, how many stones it captured, whether it went
    /// again, and then where each stone landed. Empty if there hasn't been one.
    pub fn last(&self) -> Vec<u8> {
        self.game.last().map_or(Vec::new(), mancala_move)
    }
    /// The same, for what sowing from one of the pits on the side whose turn it is would do. Pits
    /// are 0–5, toward the store. Empty if it can't be sown.
    pub fn look(&self, pit: u8) -> Vec<u8> {
        self.game.look(pit.into()).as_ref().map_or(Vec::new(), mancala_move)
    }

    /// A person's move.
    pub fn sow(&mut self, pit: u8) -> bool {
        self.game.sow(pit.into())
    }
    /// The computer's move. Returns whether it was its turn.
    pub fn step(&mut self) -> bool {
        self.game.step()
    }
    pub fn restart(&mut self) -> bool {
        self.game.restart()
    }
    pub fn undo(&mut self) -> bool {
        self.game.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.game.redo()
    }

    /// The best pit to sow from, why, and a number of stones. Why is 0 if it's only better further
    /// ahead, 1 if it goes again, 2 if it captures that many, or 3 if it stops the other side from
    /// capturing that many. Undefined if it's not a person's turn.
    pub fn hint(&self) -> Option<Vec<u8>> {
        let (pit, why) = self.game.hint()?;
        let (why, stones) = match why {
            mc::Why::Ahead => (0, 0),
            mc::Why::Again => (1, 0),
            mc::Why::Capture(n) => (2, n),
            mc::Why::Save(n) => (3, n),
        };
        Some(vec![pit as u8, why, stones])
    }
}
