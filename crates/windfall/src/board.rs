//! The board and its geometry. Bubbles are one unit across. Even rows hold
//! `WIDTH` of them, and odd rows, shifted by half a bubble, hold one fewer.

pub const WIDTH: usize = 10;
/// Rows there's room for.
pub const ROWS: usize = 13;
pub const CELLS: usize = WIDTH * ROWS;
/// From one row to the next: the height of an equilateral triangle.
pub const ROW_HEIGHT: f64 = 0.866_025_403_784_438_6;
/// Where shots start, below the last row.
pub const SHOOTER: (f64, f64) = (WIDTH as f64 / 2.0, 12.1);
/// The furthest a shot can lean from straight up, in degrees.
pub const LIMIT: f64 = 80.0;
/// How close a moving bubble gets before it sticks. Under 1, so it can slip
/// through a gap one bubble wide without a perfect aim.
const TOUCH: f64 = 0.88;

/// How many bubbles a row holds.
pub fn row_len(row: usize) -> usize {
    WIDTH - row % 2
}

/// Whether a cell is on the board: odd rows leave their last one out.
pub fn exists(cell: usize) -> bool {
    cell < CELLS && cell % WIDTH < row_len(cell / WIDTH)
}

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
        .filter(|&(r, c)| (0..=ROWS as i32).contains(&r) && c >= 0 && (c as usize) < row_len(r as usize))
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
}

/// Each cell's color, from 1. 0 is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board(pub [u8; CELLS]);

impl Board {
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&k| k == 0)
    }

    pub fn has(&self, color: u8) -> bool {
        self.0.contains(&color)
    }

    /// Follow a shot, `degrees` clockwise from straight up.
    pub fn trace(&self, degrees: f64) -> Trace {
        let lean = if degrees.is_finite() { degrees.clamp(-LIMIT, LIMIT).to_radians() } else { 0.0 };
        let (mut dx, dy) = (lean.sin(), -lean.cos());
        let (mut x, mut y) = SHOOTER;
        let mut path = vec![(x, y)];
        loop {
            let wall = match dx {
                d if d > 0.0 => (WIDTH as f64 - 0.5 - x) / d,
                d if d < 0.0 => (0.5 - x) / d,
                _ => f64::INFINITY,
            };
            let stop = self.touch((x, y), (dx, dy)).min((0.5 - y) / dy);
            let t = stop.min(wall).max(0.0);
            x += dx * t;
            y += dy * t;
            path.push((x, y));
            if stop <= wall {
                return Trace { path, cell: self.nearest((x, y)) };
            }
            dx = -dx;
        }
    }

    /// How far a bubble travels before it touches another.
    fn touch(&self, (x, y): (f64, f64), (dx, dy): (f64, f64)) -> f64 {
        let mut first = f64::INFINITY;
        for cell in (0..CELLS).filter(|&c| self.0[c] != 0) {
            let (cx, cy) = center(cell);
            let (rx, ry) = (cx - x, cy - y);
            let along = rx * dx + ry * dy;
            let off = rx * rx + ry * ry - along * along;
            if along > 0.0 && off < TOUCH * TOUCH {
                first = first.min((along - (TOUCH * TOUCH - off).sqrt()).max(0.0));
            }
        }
        first
    }

    /// The closest empty cell with something to hold on to.
    fn nearest(&self, (x, y): (f64, f64)) -> Option<usize> {
        let away = |cell: usize| {
            let (cx, cy) = center(cell);
            (cx - x).powi(2) + (cy - y).powi(2)
        };
        let ceiling = (0..WIDTH).filter(|&c| self.0[c] == 0);
        (0..CELLS)
            .filter(|&c| self.0[c] != 0)
            .flat_map(around)
            .filter(|&c| c >= CELLS || self.0[c] == 0)
            .chain(ceiling)
            .min_by(|&a, &b| away(a).total_cmp(&away(b)))
            .filter(|&c| c < CELLS)
    }

    /// The bubbles of one color joined to this one, itself first.
    pub fn group(&self, cell: usize) -> Vec<usize> {
        let mut out = vec![cell];
        let mut next = 0;
        while next < out.len() {
            for c in neighbors(out[next]) {
                if self.0[c] == self.0[cell] && !out.contains(&c) {
                    out.push(c);
                }
            }
            next += 1;
        }
        out
    }

    /// Bubbles with nothing joining them to the ceiling.
    pub fn loose(&self) -> Vec<usize> {
        let mut held = [false; CELLS];
        let mut queue: Vec<usize> = (0..WIDTH).filter(|&c| self.0[c] != 0).collect();
        while let Some(cell) = queue.pop() {
            if !std::mem::replace(&mut held[cell], true) {
                queue.extend(neighbors(cell).filter(|&c| self.0[c] != 0 && !held[c]));
            }
        }
        (0..CELLS).filter(|&c| self.0[c] != 0 && !held[c]).collect()
    }

    /// Put a bubble in an empty cell. Returns the group it pops, if that makes
    /// three or more, and what falls because of it.
    pub fn place(&mut self, cell: usize, color: u8) -> (Vec<usize>, Vec<usize>) {
        self.0[cell] = color;
        let popped = self.group(cell);
        if popped.len() < 3 {
            return (Vec::new(), Vec::new());
        }
        popped.iter().for_each(|&c| self.0[c] = 0);
        let dropped = self.loose();
        dropped.iter().for_each(|&c| self.0[c] = 0);
        (popped, dropped)
    }
}
