//! WebAssembly bindings. Each game core gets a thin `#[wasm_bindgen]`
//! wrapper here; the UI talks only to these.

use dally_minesweeper as ms;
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
        ms::Game::load(data, 0).map(|game| Minesweeper { game })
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

    /// A provably safe cell, or -1.
    pub fn hint(&self) -> i32 {
        self.game.hint().map_or(-1, |t| t as i32)
    }
}
