//! The board and its geometry. Bubbles are one unit across. Even rows hold
//! `WIDTH` of them, and odd rows, shifted by half a bubble, hold one fewer.
//!
//! Rows count from the top one, which can start out of sight above the ceiling.
//! They all come down together, and once every row is in view, the ceiling comes
//! down with them. Then there's room for that many fewer.

pub const WIDTH: usize = 10;
/// Rows there's room for in view, before the ceiling is lowered.
pub const ROWS: usize = 13;
/// The most rows that can start out of sight.
pub const HIDDEN: usize = 10;
const ALL_ROWS: usize = ROWS + HIDDEN;
pub const CELLS: usize = WIDTH * ALL_ROWS;
/// From one row to the next: the height of an equilateral triangle.
pub const ROW_HEIGHT: f64 = 0.866_025_403_784_438_6;
/// Where shots start, below the last row.
pub const SHOOTER: (f64, f64) = (WIDTH as f64 / 2.0, 12.1);
/// The furthest a shot can lean from straight up, in degrees.
pub const LIMIT: f64 = 80.0;

/// How many bubbles a row holds.
pub fn row_len(row: usize) -> usize {
    WIDTH - row % 2
}

/// Whether a cell is on the board: odd rows leave their last one out.
pub fn exists(cell: usize) -> bool {
    cell < CELLS && cell % WIDTH < row_len(cell / WIDTH)
}

/// The middle of a cell, if the top row is the first in view.
pub fn center(cell: usize) -> (f64, f64) {
    let (row, col) = (cell / WIDTH, cell % WIDTH);
    (0.5 + col as f64 + (row % 2) as f64 / 2.0, 0.5 + row as f64 * ROW_HEIGHT)
}

/// The cells around one. This counts one row past the last, so a shot that
/// would land there can be told apart from one that fits.
fn around(cell: usize) -> impl Iterator<Item = usize> {
    let (row, col) = ((cell / WIDTH) as i32, (cell % WIDTH) as i32);
    let lean = row % 2 - 1;
    [(0, -1), (0, 1), (-1, lean), (-1, lean + 1), (1, lean), (1, lean + 1)]
        .into_iter()
        .map(move |(r, c)| (row + r, col + c))
        .filter(|&(r, c)| (0..=ALL_ROWS as i32).contains(&r) && c >= 0 && (c as usize) < row_len(r as usize))
        .map(|(r, c)| r as usize * WIDTH + c as usize)
}

pub fn neighbors(cell: usize) -> impl Iterator<Item = usize> {
    around(cell).filter(|&c| c < CELLS)
}

/// Where a shot goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// The start, each bounce, and where it touches something.
    pub path: Vec<(f64, f64)>,
    /// Where it sticks. `None` if that's below the last row.
    pub cell: Option<usize>,
    /// The bubble that stopped it. `None` if that was the ceiling.
    pub hit: Option<usize>,
}

/// What a shot can be, other than a color. Each clears something by itself, and
/// never sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    /// Every bubble within two of where it lands.
    Bomb = 1,
    /// It counts as every color: each group it touches, of any size.
    Any = 2,
    /// The row of the bubble it hits, or the first in view if it hits the ceiling.
    Row = 3,
    /// Every bubble in view with the color of the one it hits.
    Color = 4,
}

impl Power {
    pub const ALL: [Power; 4] = [Power::Bomb, Power::Any, Power::Row, Power::Color];
    /// A bubble in hand is a color's number, or this and a power's.
    const FIRST: u8 = 10;

    pub fn bubble(self) -> u8 {
        Self::FIRST + self as u8
    }
    pub fn from_bubble(bubble: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.bubble() == bubble)
    }
}

/// What went, as cells, nearest to the shot first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cleared {
    pub popped: Vec<usize>,
    /// What had nothing left to hang from.
    pub dropped: Vec<usize>,
}

impl Cleared {
    pub fn len(&self) -> usize {
        self.popped.len() + self.dropped.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    /// Each cell's color, from 1. 0 is empty. Rows out of sight are full.
    pub cells: [u8; CELLS],
    /// How far down the first row is. Below 0, that many rows are out of sight.
    /// Above it, the ceiling has come down.
    pub down: i8,
}

impl Board {
    /// Rows out of sight above the ceiling.
    pub fn hidden(&self) -> usize {
        (-self.down).max(0) as usize
    }
    /// Rows the ceiling has come down.
    pub fn lowered(&self) -> usize {
        self.down.max(0) as usize
    }
    fn row_shown(&self, row: usize) -> i32 {
        row as i32 + self.down as i32
    }
    /// Bubbles in view.
    fn shown(&self) -> impl Iterator<Item = usize> {
        (self.hidden() * WIDTH..CELLS).filter(|&c| self.cells[c] != 0)
    }
    /// The cells right below the ceiling.
    fn first_row(&self) -> std::ops::Range<usize> {
        let row = self.hidden();
        row * WIDTH..row * WIDTH + row_len(row)
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|&k| k == 0)
    }

    /// Whether a color is in view.
    pub fn has(&self, color: u8) -> bool {
        self.shown().any(|c| self.cells[c] == color)
    }

    /// Rows from the first there's room for to the lowest bubble.
    pub fn depth(&self) -> usize {
        self.cells.iter().rposition(|&k| k != 0).map_or(0, |c| (self.row_shown(c / WIDTH) + 1).max(0) as usize)
    }

    /// Follow a shot, `degrees` clockwise from straight up. Every bubble has to
    /// fit above the last row.
    ///
    /// `size` is how wide the bubble is while it moves. It squishes against the
    /// others, so it's also how close their middles get before it sticks. Going
    /// from one empty cell to the next can mean passing between two bubbles
    /// whose middles are `2 * ROW_HEIGHT` apart. That takes a size under
    /// `ROW_HEIGHT`.
    pub fn trace(&self, degrees: f64, size: f64) -> Trace {
        // Measured from the first row, it's the shooter that moves.
        let shift = self.down as f64 * ROW_HEIGHT;
        let ceiling = 0.5 + self.hidden() as f64 * ROW_HEIGHT;
        let lean = if degrees.is_finite() { degrees.clamp(-LIMIT, LIMIT).to_radians() } else { 0.0 };
        let (mut dx, dy) = (lean.sin(), -lean.cos());
        let (mut x, mut y) = (SHOOTER.0, SHOOTER.1 - shift);
        let mut path = vec![SHOOTER];
        loop {
            let wall = match dx {
                d if d > 0.0 => (WIDTH as f64 - size / 2.0 - x) / d,
                d if d < 0.0 => (size / 2.0 - x) / d,
                _ => f64::INFINITY,
            };
            let (touch, hit) = self.touch((x, y), (dx, dy), size);
            let top = (ceiling - y) / dy;
            let stop = touch.min(top);
            let t = stop.min(wall).max(0.0);
            x += dx * t;
            y += dy * t;
            path.push((x, y + shift));
            if stop <= wall {
                let cell = self.nearest((x, y)).filter(|&c| self.row_shown(c / WIDTH) < ROWS as i32);
                return Trace { path, cell, hit: hit.filter(|_| touch <= top) };
            }
            dx = -dx;
        }
    }

    /// How far a bubble travels before it touches another, and which.
    fn touch(&self, (x, y): (f64, f64), (dx, dy): (f64, f64), size: f64) -> (f64, Option<usize>) {
        let mut first = (f64::INFINITY, None);
        for cell in self.shown() {
            let (cx, cy) = center(cell);
            let (rx, ry) = (cx - x, cy - y);
            let along = rx * dx + ry * dy;
            let off = rx * rx + ry * ry - along * along;
            if along > 0.0 && off < size * size {
                let gone = (along - (size * size - off).sqrt()).max(0.0);
                if gone < first.0 {
                    first = (gone, Some(cell));
                }
            }
        }
        first
    }

    /// The closest empty cell with something to hold on to, even if it's past
    /// the last row.
    fn nearest(&self, (x, y): (f64, f64)) -> Option<usize> {
        self.shown()
            .flat_map(around)
            .chain(self.first_row())
            .filter(|&c| c >= CELLS || self.cells[c] == 0)
            .min_by(|&a, &b| away(center(a), (x, y)).total_cmp(&away(center(b), (x, y))))
    }

    /// The bubbles in view of one color joined to this one, itself first.
    pub fn group(&self, cell: usize) -> Vec<usize> {
        let mut out = vec![cell];
        let mut next = 0;
        while next < out.len() {
            for c in self.beside(out[next]) {
                if self.cells[c] == self.cells[cell] && !out.contains(&c) {
                    out.push(c);
                }
            }
            next += 1;
        }
        out
    }

    /// The bubbles in view that touch a cell.
    fn beside(&self, cell: usize) -> impl Iterator<Item = usize> {
        neighbors(cell).filter(|&c| self.cells[c] != 0 && c / WIDTH >= self.hidden())
    }

    /// Bubbles in view with nothing joining them to the ceiling.
    pub fn loose(&self) -> Vec<usize> {
        let mut held = [false; CELLS];
        let mut queue: Vec<usize> = self.first_row().filter(|&c| self.cells[c] != 0).collect();
        while let Some(cell) = queue.pop() {
            if !std::mem::replace(&mut held[cell], true) {
                queue.extend(self.beside(cell).filter(|&c| !held[c]));
            }
        }
        self.shown().filter(|&c| !held[c]).collect()
    }

    /// Land a shot in an empty cell. A color sticks there, and pops its group if
    /// that makes three or more, itself included. A power-up clears what it does,
    /// and is gone. `hit` is the bubble that stopped it.
    pub fn land(&mut self, cell: usize, hit: Option<usize>, bubble: u8) -> Cleared {
        let mut popped = match Power::from_bubble(bubble) {
            None => {
                self.cells[cell] = bubble;
                let group = self.group(cell);
                if group.len() < 3 {
                    return Cleared::default();
                }
                group
            }
            Some(Power::Bomb) => self.shown().filter(|&c| away(center(c), center(cell)) < 4.1).collect(),
            Some(Power::Any) => self.beside(cell).flat_map(|c| self.group(c)).collect(),
            Some(Power::Row) => {
                let row = hit.unwrap_or(cell) / WIDTH;
                self.shown().filter(|&c| c / WIDTH == row).collect()
            }
            Some(Power::Color) => {
                let color = hit.map(|c| self.cells[c]);
                self.shown().filter(|&c| Some(self.cells[c]) == color).collect()
            }
        };
        popped.sort_by(|&a, &b| {
            let far = |c| away(center(c), center(cell));
            far(a).total_cmp(&far(b)).then(a.cmp(&b))
        });
        popped.dedup();
        popped.iter().for_each(|&c| self.cells[c] = 0);
        let dropped = self.loose();
        dropped.iter().for_each(|&c| self.cells[c] = 0);
        Cleared { popped, dropped }
    }
}

/// The distance between two points, squared.
fn away((ax, ay): (f64, f64), (bx, by): (f64, f64)) -> f64 {
    (ax - bx).powi(2) + (ay - by).powi(2)
}
