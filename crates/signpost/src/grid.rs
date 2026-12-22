//! The board: which way each square's arrow points.

/// In a list of links, a square that leads nowhere yet.
pub const NONE: u8 = 255;

/// Clockwise from up.
const DIRS: [(i32, i32); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    /// 0–7, clockwise from up. The last square's arrow means nothing.
    pub dirs: Vec<u8>,
}

impl Grid {
    pub fn len(&self) -> usize {
        self.w * self.h
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Squares in direction `dir` from `cell`, nearest first.
    pub fn ray(&self, cell: usize, dir: u8) -> impl Iterator<Item = usize> + use<> {
        let (w, h) = (self.w as i32, self.h as i32);
        let (dx, dy) = DIRS[dir as usize];
        let (x, y) = (cell as i32 % w, cell as i32 / w);
        (1..)
            .map(move |k| (x + k * dx, y + k * dy))
            .take_while(move |&(x, y)| x >= 0 && y >= 0 && x < w && y < h)
            .map(move |(x, y)| (y * w + x) as usize)
    }

    /// Squares the arrow on `cell` points at, nearest first.
    pub fn ahead(&self, cell: usize) -> impl Iterator<Item = usize> + use<> {
        self.ray(cell, self.dirs[cell])
    }

    pub fn points(&self, from: usize, to: usize) -> bool {
        self.ahead(from).any(|c| c == to)
    }
}
