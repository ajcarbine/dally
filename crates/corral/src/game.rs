//! Playable game state: the field, the balls, and the wall being built.

use dally_rng::Rng;

const SAVE_VERSION: u8 = 1;

/// Lengths are in cells. The top left corner is at 0, and down is positive.
pub const WIDTH: usize = 20;
pub const HEIGHT: usize = 26;
pub const CELLS: usize = WIDTH * HEIGHT;
/// Just under half a cell, so a ball fits through any gap. Then an area stays
/// open exactly when a ball can get to it.
pub const RADIUS: f64 = 0.45;

pub const MOST_BALLS: u8 = 10;

/// Seconds. Nothing moves more than a small part of a cell in one. A ball has to
/// move less than it has to spare in a gap one cell wide, which is 0.1.
const STEP: f64 = 1.0 / 240.0;
/// Seconds that one call can catch up on.
const CATCH_UP: f64 = 0.25;
/// Balls set off at least this many degrees from level and from upright. They
/// keep their angle, so none ends up bouncing back and forth on one line.
const LEAN: f64 = 30.0;
/// Balls start at least this far apart, from middle to middle.
const APART: f64 = 2.0;
/// Balls that touch bounce back along each direction that makes up at least this share
/// of the way between them. It splits the circle evenly: level, upright, and slanted.
const SLANT: f64 = 0.38;
/// Touching isn't overlapping.
const HAIR: f64 = 1e-9;

#[derive(Debug)]
pub struct Level {
    /// How far a ball goes in a second.
    pub speed: f64,
    /// How far each half of a wall grows in a second.
    pub growth: f64,
    /// Lives on each board, on top of one for each ball.
    pub spare: u8,
    /// How much of the field to close off, in percent.
    pub goal: u32,
}

pub const LEVELS: [Level; 3] = [
    Level { speed: 8.0, growth: 15.0, spare: 3, goal: 70 },
    Level { speed: 10.5, growth: 14.0, spare: 2, goal: 75 },
    Level { speed: 13.0, growth: 13.0, spare: 1, goal: 80 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Open = 0,
    Wall = 1,
    /// Closed off, with no ball in it. Walls with nothing open beside them join it.
    Filled = 2,
}

/// What happened as time passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A ball hit the wall before it was done, so all of it is gone.
    Broke,
    /// Both halves got to their ends, and the wall is there to stay.
    Built,
    /// An area with no ball in it filled in.
    Filled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}

/// Where a wall would go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    /// Up and down, rather than across.
    pub upright: bool,
    /// The column it's in, or the row if it goes across.
    pub line: u8,
    /// The side of a cell that both halves grow from.
    pub split: u8,
    /// Where the halves stop.
    pub from: u8,
    pub to: u8,
}

/// Left, top, right, and bottom.
type Area = [f64; 4];

/// A half that has got to its end is solid, but it's only there to stay once the
/// other has too.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wall {
    aim: Aim,
    /// How long each half is so far.
    long: [f64; 2],
}

impl Wall {
    fn full(&self, half: usize) -> f64 {
        let Aim { split, from, to, .. } = self.aim;
        (if half == 0 { split - from } else { to - split }) as f64
    }
    fn done(&self, half: usize) -> bool {
        self.long[half] == self.full(half)
    }
    fn area(&self, half: usize) -> Area {
        let Aim { upright, line, split, .. } = self.aim;
        let (line, split, long) = (line as f64, split as f64, self.long[half]);
        let (from, to) = if half == 0 { (split - long, split) } else { (split, split + long) };
        if upright { [line, from, line + 1.0, to] } else { [from, line, to, line + 1.0] }
    }
}

impl Ball {
    /// Bounce off another ball, if they touch. Each only turns around, so both keep their
    /// speed and how steep they go. They're never moved, so neither can end up in a wall.
    fn meet(&mut self, other: &mut Ball) {
        let (dx, dy) = (other.x - self.x, other.y - self.y);
        let far = dx.hypot(dy);
        let closing = dx * (other.vx - self.vx) + dy * (other.vy - self.vy) < 0.0;
        if far >= 2.0 * RADIUS || !closing {
            return;
        }
        if dx.abs() > SLANT * far {
            self.vx = -self.vx.abs().copysign(dx);
            other.vx = other.vx.abs().copysign(dx);
        }
        if dy.abs() > SLANT * far {
            self.vy = -self.vy.abs().copysign(dy);
            other.vy = other.vy.abs().copysign(dy);
        }
    }
    fn overlaps(&self, [left, top, right, bottom]: Area) -> bool {
        let over = |at: f64, from: f64, to: f64| at + RADIUS > from + HAIR && at - RADIUS < to - HAIR;
        right > left && bottom > top && over(self.x, left, right) && over(self.y, top, bottom)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    level: u8,
    /// Where the balls start, and which way they go.
    seed: u64,
    lives: u8,
    cells: [Cell; CELLS],
    balls: Vec<Ball>,
    wall: Option<Wall>,
    /// Time passed that doesn't fill a step yet.
    owed: f64,
}

impl Game {
    /// `level` is 0 to 2, easiest first. The same seed always gives the same board.
    pub fn new(level: u8, balls: u8, seed: u64) -> Self {
        let level = level.min(LEVELS.len() as u8 - 1);
        let balls = balls.clamp(1, MOST_BALLS);
        let speed = LEVELS[level as usize].speed;
        let mut rng = Rng::new(seed);
        let mut chance = || rng.below(1 << 20) as f64 / (1 << 20) as f64;
        let count = balls as usize;
        let mut balls: Vec<Ball> = Vec::with_capacity(count);
        while balls.len() < count {
            // Clear of the edges, so the first bounce is never at once.
            let x = 2.0 + chance() * (WIDTH as f64 - 4.0);
            let y = 2.0 + chance() * (HEIGHT as f64 - 4.0);
            let (sin, cos) = (LEAN + chance() * (90.0 - 2.0 * LEAN)).to_radians().sin_cos();
            let mut way = || if chance() < 0.5 { -speed } else { speed };
            let ball = Ball { x, y, vx: way() * cos, vy: way() * sin };
            if balls.iter().all(|b| (b.x - x).hypot(b.y - y) >= APART) {
                balls.push(ball);
            }
        }
        let lives = balls.len() as u8 + LEVELS[level as usize].spare;
        Game { level, seed, lives, cells: [Cell::Open; CELLS], balls, wall: None, owed: 0.0 }
    }

    /// The same board from the start.
    pub fn restart(&mut self) {
        *self = Game::new(self.level, self.balls.len() as u8, self.seed);
    }

    pub fn rules(&self) -> &'static Level {
        &LEVELS[self.level as usize]
    }
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn lives(&self) -> u8 {
        self.lives
    }
    fn most_lives(&self) -> u8 {
        self.balls.len() as u8 + self.rules().spare
    }
    pub fn cells(&self) -> &[Cell; CELLS] {
        &self.cells
    }
    /// The middle of each ball right now.
    pub fn balls(&self) -> impl ExactSizeIterator<Item = (f64, f64)> {
        self.balls.iter().map(|b| (b.x + b.vx * self.owed, b.y + b.vy * self.owed))
    }
    /// The halves of a wall that isn't finished: whether each has got to its end, and
    /// its left, top, right, and bottom. The left or upper one comes first.
    pub fn growing(&self) -> impl Iterator<Item = (bool, Area)> {
        self.wall.iter().flat_map(|w| [0, 1].map(|half| (w.done(half), w.area(half))))
    }
    fn closed(&self) -> usize {
        self.cells.iter().filter(|&&c| c != Cell::Open).count()
    }
    /// How much of the field is closed off, in whole percents. Walls count.
    pub fn percent(&self) -> u32 {
        (self.closed() * 100 / CELLS) as u32
    }
    pub fn solved(&self) -> bool {
        self.percent() >= self.rules().goal
    }
    pub fn over(&self) -> bool {
        self.lives == 0
    }
    /// Starting this board over would lose something.
    pub fn started(&self) -> bool {
        self.wall.is_some() || self.lives < self.most_lives() || self.closed() > 0
    }

    fn open(&self, col: i32, row: i32) -> bool {
        let inside = (0..WIDTH as i32).contains(&col) && (0..HEIGHT as i32).contains(&row);
        inside && self.cells[row as usize * WIDTH + col as usize] == Cell::Open
    }

    /// Where a wall from this spot would go. If the spot isn't open, the closest
    /// one within `slack` will do.
    pub fn aim(&self, x: f64, y: f64, upright: bool, slack: f64) -> Option<Aim> {
        if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 {
            return None;
        }
        let away = |c: usize| {
            let (left, top) = ((c % WIDTH) as f64, (c / WIDTH) as f64);
            (x - x.clamp(left, left + 1.0)).hypot(y - y.clamp(top, top + 1.0))
        };
        // On the line between two cells, both are 0 away. Take the one the spot is in.
        let within = |c: usize| c % WIDTH == x.floor() as usize && c / WIDTH == y.floor() as usize;
        let open = (0..CELLS).filter(|&c| self.cells[c] == Cell::Open && (within(c) || away(c) < slack));
        let cell = open.min_by(|&a, &b| (!within(a), away(a)).partial_cmp(&(!within(b), away(b))).unwrap())?;
        let (col, row) = ((cell % WIDTH) as i32, (cell / WIDTH) as i32);
        let (line, along, at) = if upright { (col, row, y) } else { (row, col, x) };
        let split = (at.round() as i32).clamp(along, along + 1);
        let free = |i: i32| if upright { self.open(line, i) } else { self.open(i, line) };
        let from = (0..split).rev().find(|&i| !free(i)).map_or(0, |i| i + 1);
        let to = (split..).find(|&i| !free(i)).unwrap_or(split);
        Some(Aim { upright, line: line as u8, split: split as u8, from: from as u8, to: to as u8 })
    }

    /// Start a wall, as `aim` says. Not while another is growing, or right on a
    /// ball, where it could only break.
    pub fn build(&mut self, x: f64, y: f64, upright: bool, slack: f64) -> bool {
        if self.wall.is_some() || self.solved() || self.over() {
            return false;
        }
        let Some(aim) = self.aim(x, y, upright, slack) else { return false };
        let Aim { line, split, .. } = aim;
        let (l, s) = (line as f64, split as f64);
        let spot = if upright { [l, s - 0.5, l + 1.0, s + 0.5] } else { [s - 0.5, l, s + 0.5, l + 1.0] };
        if self.balls.iter().any(|b| b.overlaps(spot)) {
            return false;
        }
        self.wall = Some(Wall { aim, long: [0.0; 2] });
        true
    }

    /// Let this many seconds pass, and say what happened.
    pub fn advance(&mut self, seconds: f64) -> Vec<Event> {
        let mut events = Vec::new();
        if self.solved() || self.over() || seconds.is_nan() {
            return events;
        }
        self.owed += seconds.clamp(0.0, CATCH_UP);
        let steps = (self.owed / STEP) as usize;
        self.owed -= steps as f64 * STEP;
        for _ in 0..steps {
            self.step(&mut events);
            if self.solved() || self.over() {
                // Nothing is in motion any more.
                self.wall = None;
                self.owed = 0.0;
                break;
            }
        }
        events
    }

    fn step(&mut self, events: &mut Vec<Event>) {
        let mut balls = std::mem::take(&mut self.balls);
        balls.iter_mut().for_each(|b| self.travel(b));
        for i in 1..balls.len() {
            let (before, rest) = balls.split_at_mut(i);
            before.iter_mut().for_each(|b| b.meet(&mut rest[0]));
        }
        self.balls = balls;
        self.grow(events);
    }

    /// Move a ball, one direction at a time. A ball takes up a square here, so its
    /// angle never changes. At a corner that's off by less than anyone can see.
    fn travel(&self, b: &mut Ball) {
        let step = b.vx * STEP;
        b.x += step;
        if self.blocked(b) {
            // The side of the cell it ran into, and as far back from it as it went past.
            let edge = if step > 0.0 { (b.x + RADIUS).floor() - RADIUS } else { (b.x - RADIUS).ceil() + RADIUS };
            b.x = 2.0 * edge - b.x;
            b.vx = -b.vx;
        }
        let step = b.vy * STEP;
        b.y += step;
        if self.blocked(b) {
            let edge = if step > 0.0 { (b.y + RADIUS).floor() - RADIUS } else { (b.y - RADIUS).ceil() + RADIUS };
            b.y = 2.0 * edge - b.y;
            b.vy = -b.vy;
        }
    }

    /// The cells a ball is in.
    fn under(b: &Ball) -> impl Iterator<Item = (i32, i32)> + use<> {
        let span = |at: f64| (at - RADIUS + HAIR).floor() as i32..=(at + RADIUS - HAIR).floor() as i32;
        let cols = span(b.x);
        span(b.y).flat_map(move |row| cols.clone().map(move |col| (col, row)))
    }
    fn blocked(&self, b: &Ball) -> bool {
        let ended = |w: &Wall| (0..2).any(|half| w.done(half) && b.overlaps(w.area(half)));
        Game::under(b).any(|(col, row)| !self.open(col, row)) || self.wall.as_ref().is_some_and(ended)
    }

    fn grow(&mut self, events: &mut Vec<Event>) {
        let Some(mut wall) = self.wall.take() else { return };
        for half in 0..2 {
            if wall.done(half) {
                continue;
            }
            wall.long[half] = (wall.long[half] + self.rules().growth * STEP).min(wall.full(half));
            // Checked even as it gets to its end, so it can't turn solid around a ball.
            if self.balls.iter().any(|b| b.overlaps(wall.area(half))) {
                self.lives -= 1;
                events.push(Event::Broke);
                return;
            }
        }
        if !(wall.done(0) && wall.done(1)) {
            self.wall = Some(wall);
            return;
        }
        for half in 0..2 {
            let [left, top, right, bottom] = wall.area(half).map(|v| v as usize);
            for row in top..bottom {
                self.cells[row * WIDTH + left..row * WIDTH + right].fill(Cell::Wall);
            }
        }
        events.push(Event::Built);
        if self.fill() {
            events.push(Event::Filled);
        }
        self.merge();
    }

    /// A wall with nothing open beside it, not even at a corner, has nothing left to
    /// hold back.
    fn merge(&mut self) {
        for cell in 0..CELLS {
            let (col, row) = ((cell % WIDTH) as i32, (cell / WIDTH) as i32);
            let beside = |by: i32| (col - 1..=col + 1).any(|c| self.open(c, row + by));
            if self.cells[cell] == Cell::Wall && !(-1..=1).any(beside) {
                self.cells[cell] = Cell::Filled;
            }
        }
    }

    /// Fill every open area without a ball in it, and say whether there were any.
    fn fill(&mut self) -> bool {
        let mut reached = [false; CELLS];
        let mut next: Vec<(i32, i32)> = self.balls.iter().flat_map(Game::under).collect();
        while let Some((col, row)) = next.pop() {
            if self.open(col, row) && !std::mem::replace(&mut reached[row as usize * WIDTH + col as usize], true) {
                next.extend([(col - 1, row), (col + 1, row), (col, row - 1), (col, row + 1)]);
            }
        }
        let mut any = false;
        for (cell, reached) in self.cells.iter_mut().zip(reached) {
            if *cell == Cell::Open && !reached {
                *cell = Cell::Filled;
                any = true;
            }
        }
        any
    }

    /// Compact binary snapshot, everything in motion included.
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![SAVE_VERSION, self.level, self.balls.len() as u8, self.lives];
        out.extend(self.seed.to_le_bytes());
        out.extend(self.cells.map(|c| c as u8));
        let mut numbers: Vec<f64> = self.balls.iter().flat_map(|b| [b.x, b.y, b.vx, b.vy]).collect();
        if let Some(Wall { aim, long }) = self.wall {
            out.extend([1, aim.upright as u8, aim.line, aim.split]);
            numbers.extend(long);
        } else {
            out.push(0);
        }
        out.extend(numbers.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// Restore from `save` output. `None` if the data is damaged.
    pub fn load(data: &[u8]) -> Option<Self> {
        let mut r = Reader(data);
        let [version, level, balls, lives] = r.bytes()?;
        let rules = LEVELS.get(level as usize)?;
        if version != SAVE_VERSION || !(1..=MOST_BALLS).contains(&balls) || lives > balls + rules.spare {
            return None;
        }
        let seed = u64::from_le_bytes(r.bytes()?);
        let mut cells = [Cell::Open; CELLS];
        for cell in &mut cells {
            *cell = match r.bytes()? {
                [0] => Cell::Open,
                [1] => Cell::Wall,
                [2] => Cell::Filled,
                _ => return None,
            };
        }
        let aimed = match r.bytes()? {
            [0] => None,
            [1] => Some(r.bytes()?),
            _ => return None,
        };
        let mut game = Game { level, seed, lives, cells, balls: Vec::new(), wall: None, owed: 0.0 };
        for _ in 0..balls {
            let b = Ball { x: r.number()?, y: r.number()?, vx: r.number()?, vy: r.number()? };
            let least = rules.speed * (LEAN.to_radians().sin() - 1e-6);
            let true_speed = (b.vx.hypot(b.vy) / rules.speed - 1.0).abs() < 1e-6 && b.vx.abs() > least && b.vy.abs() > least;
            if !true_speed || !(0.0..=WIDTH as f64).contains(&b.x) || !(0.0..=HEIGHT as f64).contains(&b.y) || game.blocked(&b) {
                return None;
            }
            game.balls.push(b);
        }
        // Nothing is left open without a ball in it.
        if game.clone().fill() {
            return None;
        }
        if let Some([upright, line, split]) = aimed {
            let upright = upright == 1;
            let long = [r.number()?, r.number()?];
            // At least one of the cells beside the split is open, so aiming there finds the rest.
            let spot = |along: f64| if upright { (line as f64 + 0.5, along) } else { (along, line as f64 + 0.5) };
            let near = [-0.1, 0.1].map(|by| spot(split as f64 + by));
            let aim = near.into_iter().find_map(|(x, y)| game.aim(x, y, upright, 0.0)).filter(|a| a.split == split)?;
            let wall = Wall { aim, long };
            let sound = (0..2).all(|half| (0.0..=wall.full(half)).contains(&long[half]));
            let clear = !(0..2).any(|half| game.balls.iter().any(|b| b.overlaps(wall.area(half))));
            if !sound || !clear || (wall.done(0) && wall.done(1)) || game.solved() || game.over() {
                return None;
            }
            game.wall = Some(wall);
        }
        r.0.is_empty().then_some(game)
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*first)
    }
    fn number(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.bytes()?)).filter(|v| v.is_finite())
    }
}
