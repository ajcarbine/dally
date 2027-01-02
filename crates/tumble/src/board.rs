//! The tiles, and what a swap does to them.
//!
//! Each column is one number, three bits to a tile, from the bottom up. That makes a board small
//! to copy and quick to compare, and lets a whole column be checked for lines at once. A second
//! number for each column has the power-ups, in the same places.
//!
//! After each line goes and what's above it falls, new tiles drop into the gaps, column by column from
//! the left. They never run out, so the board is always full.
//!
//! Squares can start covered. Clearing a tile on one takes off a layer, and it stays off: what falls there
//! next doesn't matter.

use dally_rng::Rng;

/// The most columns and rows a board can have, and the most colors.
pub const WIDE: usize = 8;
pub const HIGH: usize = 10;
pub const COLORS: usize = 6;

/// What a prism has for a color. It isn't one, so it's never in a line.
pub const PRISM: u8 = 7;

/// What a tile is worth, at the first step of a swap. It's worth that much more at each one after, and
/// that much more for each power-up that goes off in the same step.
pub const POINTS: u32 = 10;

const BITS: usize = 3;
/// The lowest bit of every tile in a column.
const LOW: u32 = 0o11_1111_1111;

/// Something for each tile in each column: a bit at the lowest bit of those it's true of.
type Marks = [u32; WIDE];

/// A tile that does more than go when it's cleared. It keeps its color, apart from a prism.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Power {
    /// Clears its row. From four stacked up.
    Row = 1,
    /// Clears its column. From four side by side.
    Column = 2,
    /// Clears every tile around it. From a line across meeting one going up.
    Burst = 3,
    /// Clears every tile of the color it's swapped with, or of the most common one if something else
    /// clears it. If it's swapped with another power-up, that whole color turns into those and goes off.
    /// Swapping two clears the board. From five in a line.
    Prism = 4,
}

impl Power {
    fn from_bits(bits: u32) -> Option<Self> {
        [Power::Row, Power::Column, Power::Burst].into_iter().find(|&p| p as u32 == bits)
    }
}

/// A column and a row, from the bottom left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spot {
    pub x: u8,
    pub y: u8,
}

/// Two neighbors trading places: a tile, and the one to its right or above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Swap {
    pub at: Spot,
    pub up: bool,
}

impl Swap {
    /// `None` if they aren't neighbors.
    pub fn between(a: Spot, b: Spot) -> Option<Self> {
        let (at, to) = if (a.x, a.y) < (b.x, b.y) { (a, b) } else { (b, a) };
        match (to.x - at.x, to.y.checked_sub(at.y)?) {
            (1, 0) => Some(Swap { at, up: false }),
            (0, 1) => Some(Swap { at, up: true }),
            _ => None,
        }
    }

    pub fn other(self) -> Spot {
        let Spot { x, y } = self.at;
        if self.up { Spot { x, y: y + 1 } } else { Spot { x: x + 1, y } }
    }
}

/// What stays the same for a whole game: the size of the board, and what picks the tiles that drop in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub columns: usize,
    pub rows: usize,
    pub colors: usize,
    pub seed: u64,
}

impl Setup {
    /// The color of the `n`th tile to drop in, from 0. It's the same each time, so undo doesn't change it.
    pub fn next(&self, n: u32) -> u8 {
        let mut rng = Rng::new(self.seed ^ (n as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        1 + rng.below(self.colors) as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Board {
    colors: [u32; WIDE],
    /// A `Power` for each tile that has one, apart from prisms.
    powers: [u32; WIDE],
    /// The squares with a layer over them, and those with a second one over that.
    covers: [Marks; 2],
    /// How many have dropped in.
    used: u32,
    points: u32,
}

/// One step of a swap. First some tiles go, and some turn into power-ups. Then the ones above
/// fall, and new ones drop in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub gone: Vec<Spot>,
    /// Those a prism turned into power-ups first, to match the one it was swapped with.
    pub turned: Vec<(Spot, Power)>,
    /// What went off, in order, and from where. Two power-ups swapped with each other can go off as
    /// something else: see `Board::combine`.
    pub fired: Vec<(Spot, Power)>,
    pub made: Vec<(Spot, Power)>,
    /// With their colors, and where they end up.
    pub new: Vec<(Spot, u8)>,
    /// The squares that lose a layer, and how many each has left.
    pub uncovered: Vec<(Spot, u8)>,
    pub points: u32,
}

/// The lowest bit of each tile that's there.
const fn there(column: u32) -> u32 {
    (column | column >> 1 | column >> 2) & LOW
}

/// The lowest bit of each tile that's the same color in both.
const fn same(a: u32, b: u32) -> u32 {
    there(a) & !there(a ^ b) & !(a & a >> 1 & a >> 2)
}

const fn bit(y: usize) -> u32 {
    1 << (BITS * y)
}

/// The tile at the lowest bit that's set.
fn first(marks: &Marks) -> Option<(usize, usize)> {
    marks.iter().enumerate().find(|(_, m)| **m != 0).map(|(x, m)| (x, m.trailing_zeros() as usize / BITS))
}

fn count(marks: &Marks) -> u32 {
    marks.iter().map(|m| m.count_ones()).sum()
}

fn spot(x: usize, y: usize) -> Spot {
    Spot { x: x as u8, y: y as u8 }
}

impl Board {
    /// From the colors in each column, 1 and up, from the bottom. `None` if it doesn't fit.
    pub fn new<C: AsRef<[u8]>>(columns: impl IntoIterator<Item = C>) -> Option<Self> {
        let mut board = Board::default();
        for (x, column) in columns.into_iter().enumerate() {
            let column = column.as_ref();
            if x >= WIDE || column.len() > HIGH || column.iter().any(|&c| c == 0 || c as usize > COLORS && c != PRISM) {
                return None;
            }
            board.colors[x] = column.iter().rev().fold(0, |all, &c| all << BITS | c as u32);
        }
        Some(board)
    }

    /// Make a tile a power-up, in place of any it was. A prism has no color to go back to, so it stays one.
    pub fn set_power(&mut self, at: Spot, power: Power) {
        if self.color(at) == PRISM {
            return;
        }
        let (x, shift) = (at.x as usize, BITS * at.y as usize);
        self.powers[x] &= !(7 << shift);
        if power == Power::Prism {
            self.colors[x] |= 7 << shift;
        } else {
            self.powers[x] |= (power as u32) << shift;
        }
    }

    /// 0 if there's no tile there.
    pub fn color(&self, at: Spot) -> u8 {
        if at.x as usize >= WIDE || at.y as usize >= HIGH {
            return 0;
        }
        (self.colors[at.x as usize] >> (BITS * at.y as usize) & 7) as u8
    }

    pub fn power(&self, at: Spot) -> Option<Power> {
        match self.color(at) {
            0 => None,
            PRISM => Some(Power::Prism),
            _ => Power::from_bits(self.powers[at.x as usize] >> (BITS * at.y as usize) & 7),
        }
    }

    pub fn points(&self) -> u32 {
        self.points
    }

    /// Cover a square with up to two layers.
    pub fn cover(&mut self, at: Spot, layers: u8) {
        for (n, cover) in self.covers.iter_mut().enumerate() {
            let column = &mut cover[at.x as usize];
            *column = *column & !bit(at.y as usize) | if layers as usize > n { bit(at.y as usize) } else { 0 };
        }
    }

    /// How many layers are over a square.
    pub fn layers(&self, at: Spot) -> u8 {
        self.covers.iter().filter(|cover| cover[at.x as usize] & bit(at.y as usize) != 0).count() as u8
    }

    /// How many layers there are on the whole board.
    pub fn covered(&self) -> u32 {
        self.covers.iter().map(count).sum()
    }

    /// Take a layer off each of these squares that has one.
    fn uncover(&mut self, squares: &Marks) {
        let [lower, upper] = &mut self.covers;
        for x in 0..WIDE {
            lower[x] &= !(squares[x] & !upper[x]);
            upper[x] &= !squares[x];
        }
    }

    pub fn height(&self, x: usize) -> usize {
        there(self.colors[x]).count_ones() as usize
    }

    pub fn tiles(&self) -> usize {
        (0..WIDE).map(|x| self.height(x)).sum()
    }

    /// Trade places, whether or not it lines anything up.
    fn trade(&mut self, swap: Swap) {
        let (a, b) = (swap.at, swap.other());
        for columns in [&mut self.colors, &mut self.powers] {
            let get = |at: Spot| columns[at.x as usize] >> (BITS * at.y as usize) & 7;
            let change = get(a) ^ get(b);
            for at in [a, b] {
                columns[at.x as usize] ^= change << (BITS * at.y as usize);
            }
        }
    }

    /// Each tile that's the first of three in a row, across and going up.
    fn threes(&self) -> (Marks, Marks) {
        let c = &self.colors;
        let (mut across, mut up) = ([0; WIDE], [0; WIDE]);
        for x in 0..WIDE {
            let next = same(c[x], c[x] >> BITS);
            up[x] = next & next >> BITS;
            if x + 2 < WIDE {
                across[x] = same(c[x], c[x + 1]) & same(c[x + 1], c[x + 2]);
            }
        }
        (across, up)
    }

    pub fn has_line(&self) -> bool {
        let (across, up) = self.threes();
        (0..WIDE).any(|x| across[x] | up[x] != 0)
    }

    /// Every tile of a color.
    fn all_of(&self, color: u8) -> Marks {
        self.colors.map(|c| there(c) & !there(c ^ (LOW * color as u32)))
    }

    /// Every power-up a set of lines makes, and where. A tile that was swapped into a line is the one
    /// that turns. Otherwise it's the middle one.
    fn makes(&self, across: &Marks, up: &Marks, swap: Option<Swap>) -> Vec<(Spot, Power)> {
        let mut made: Vec<(Spot, Power)> = Vec::new();
        // Each whole line: where it starts, how long it is, and whether it goes up.
        let mut lines: Vec<(usize, usize, usize, bool)> = Vec::new();
        for x in 0..WIDE {
            for y in 0..HIGH {
                if up[x] & bit(y) != 0 && (y == 0 || up[x] & bit(y - 1) == 0) {
                    lines.push((x, y, 2 + (y..HIGH).take_while(|&y| up[x] & bit(y) != 0).count(), true));
                }
                if across[x] & bit(y) != 0 && (x == 0 || across[x - 1] & bit(y) == 0) {
                    lines.push((x, y, 2 + (x..WIDE).take_while(|&x| across[x] & bit(y) != 0).count(), false));
                }
            }
        }
        let tile = |&(x, y, _, up): &(usize, usize, usize, bool), k: usize| if up { spot(x, y + k) } else { spot(x + k, y) };
        let turning = |line: &(usize, usize, usize, bool)| {
            let moved = swap.and_then(|s| (0..line.2).map(|k| tile(line, k)).find(|&at| at == s.at || at == s.other()));
            moved.unwrap_or(tile(line, line.2 / 2))
        };
        // The best use for each line first. One that meets another is only used once.
        let mut used = vec![false; lines.len()];
        for (i, line) in lines.iter().enumerate() {
            if line.2 >= 5 {
                used[i] = true;
                made.push((turning(line), Power::Prism));
            }
        }
        for (i, a) in lines.iter().enumerate().filter(|(_, l)| l.3) {
            for (j, b) in lines.iter().enumerate().filter(|(_, l)| !l.3) {
                let meet = (b.0..b.0 + b.2).contains(&a.0) && (a.1..a.1 + a.2).contains(&b.1);
                if meet && !used[i] && !used[j] {
                    (used[i], used[j]) = (true, true);
                    made.push((spot(a.0, b.1), Power::Burst));
                }
            }
        }
        for (i, line) in lines.iter().enumerate() {
            // A tile only turns into one thing, so a prism there comes first.
            let at = turning(line);
            if line.2 == 4 && !used[i] && made.iter().all(|m| m.0 != at) {
                made.push((at, if line.3 { Power::Row } else { Power::Column }));
            }
        }
        made
    }

    /// What two power-ups do when they're swapped with each other, and all that it clears. `None` if
    /// they aren't both power-ups, or if one is a prism.
    ///
    /// - Two that clear lines clear a row and a column, which cross.
    /// - A burst makes one of those three lines wide. By an edge, it's the three nearest.
    /// - Two bursts each reach twice as far.
    fn combine(&self, swap: Swap, setup: &Setup) -> Option<(Vec<(Spot, Power)>, Marks)> {
        use Power::*;
        let (a, b) = (swap.at, swap.other());
        let wide = |line: Power, at: Spot| {
            let three = |n: u8, size: usize| (n.min((size as u8).saturating_sub(2)).max(1) - 1..).take(3);
            if line == Row {
                three(at.y, setup.rows).map(|y| (Spot { x: at.x, y }, Row)).collect()
            } else {
                three(at.x, setup.columns).map(|x| (Spot { x, y: at.y }, Column)).collect()
            }
        };
        let fired: Vec<(Spot, Power)> = match (self.power(a)?, self.power(b)?) {
            (Prism, _) | (_, Prism) => return None,
            (Burst, Burst) => vec![(a, Burst), (b, Burst)],
            (Burst, line) => wide(line, a),
            (line, Burst) => wide(line, b),
            (Column, _) => vec![(a, Column), (b, Row)],
            (Row, _) => vec![(a, Row), (b, Column)],
        };
        let hit = std::array::from_fn(|x| {
            let rows = (0..HIGH).filter(|&y| {
                fired.iter().any(|&(at, power)| match power {
                    Row => at.y as usize == y,
                    Column => at.x as usize == x,
                    _ => x.abs_diff(at.x as usize) <= 2 && y.abs_diff(at.y as usize) <= 2,
                })
            });
            rows.fold(0, |all, y| all | bit(y)) & there(self.colors[x])
        });
        Some((fired, hit))
    }

    /// Set off every power-up that's going, and any they reach. `gone` grows to match.
    fn set_off(&self, gone: &mut Marks, kept: &Marks, mut fired: impl FnMut(Spot, Power)) {
        let mut done = [0; WIDE];
        loop {
            let ready = std::array::from_fn(|x| gone[x] & !done[x] & (there(self.powers[x]) | prisms(self.colors[x])));
            let Some((x, y)) = first(&ready) else { return };
            done[x] |= bit(y);
            let at = spot(x, y);
            let power = self.power(at).expect("it was marked as one");
            fired(at, power);
            let reach: Marks = match power {
                Power::Row => [bit(y); WIDE],
                Power::Column => std::array::from_fn(|i| if i == x { LOW } else { 0 }),
                Power::Burst => {
                    let rows = bit(y) | bit(y) >> BITS | if y + 1 < HIGH { bit(y + 1) } else { 0 };
                    std::array::from_fn(|i| if i.abs_diff(x) <= 1 { rows } else { 0 })
                }
                Power::Prism => {
                    // The most common of what's staying, or else it's wasted.
                    let left = |c: u8| self.all_of(c).iter().zip(&*gone).map(|(all, gone)| (all & !gone).count_ones()).sum::<u32>();
                    self.all_of((1..=COLORS as u8).rev().max_by_key(|&c| left(c)).expect("there are some"))
                }
            };
            for x in 0..WIDE {
                gone[x] |= reach[x] & there(self.colors[x]) & !kept[x];
            }
        }
    }

    /// The next step: whatever is lined up goes, the rest fall, and more drop in. `None` if nothing
    /// is lined up. `swap` is the one just made, at the first step, and `n` is which step it is.
    fn advance(&mut self, setup: &Setup, swap: Option<Swap>, n: u32, mut step: Option<&mut Step>) -> bool {
        let (across, up) = self.threes();
        let mut gone = [0; WIDE];
        for x in 0..WIDE {
            gone[x] |= up[x] | up[x] << BITS | up[x] << (2 * BITS);
            if x + 2 < WIDE {
                (x..x + 3).for_each(|i| gone[i] |= across[x]);
            }
        }
        let lined = count(&gone);
        let mut before = *self;
        let mut powers = 0;
        // Those a prism turned. However many there are, they're worth no more than the one they match.
        let mut turned = [0; WIDE];
        if let Some((fired, hit)) = swap.and_then(|swap| self.combine(swap, setup)) {
            powers += 2;
            (0..WIDE).for_each(|x| gone[x] |= hit[x]);
            for at in swap.into_iter().flat_map(|s| [s.at, s.other()]) {
                gone[at.x as usize] |= bit(at.y as usize);
                // It has already gone off.
                before.powers[at.x as usize] &= !(7 << (BITS * at.y as usize));
            }
            if let Some(step) = step.as_deref_mut() {
                step.fired = fired;
            }
        }
        // A prism goes with whatever it was swapped with.
        if let Some(swap) = swap {
            let (a, b) = (self.color(swap.at), self.color(swap.other()));
            if a == PRISM || b == PRISM {
                let mark = |at: Spot, gone: &mut Marks| gone[at.x as usize] |= bit(at.y as usize);
                let all = if a == b { self.colors.map(there) } else { self.all_of(if a == PRISM { b } else { a }) };
                (0..WIDE).for_each(|x| gone[x] |= all[x]);
                // Next to another power-up, it first makes that whole color match.
                let match_to = self.power(if a == PRISM { swap.other() } else { swap.at }).filter(|_| a != b);
                if let Some(power) = match_to {
                    for x in 0..WIDE {
                        turned[x] = all[x] & !there(self.powers[x]);
                        before.powers[x] |= turned[x] * power as u32;
                        if let Some(step) = step.as_deref_mut() {
                            step.turned.extend((0..HIGH).filter(|&y| turned[x] & bit(y) != 0).map(|y| (spot(x, y), power)));
                        }
                    }
                }
                for (at, color) in [(swap.at, a), (swap.other(), b)] {
                    mark(at, &mut gone);
                    if color == PRISM {
                        powers += 1;
                        // It has already gone off.
                        before.colors[at.x as usize] &= !(6 << (BITS * at.y as usize));
                        if let Some(step) = step.as_deref_mut() {
                            step.fired.push((at, Power::Prism));
                        }
                    }
                }
            }
        }
        if gone == [0; WIDE] {
            return false;
        }

        let made = if lined > 3 { self.makes(&across, &up, swap) } else { Vec::new() };
        let mut kept = [0; WIDE];
        made.iter().for_each(|(at, _)| kept[at.x as usize] |= bit(at.y as usize));
        before.set_off(&mut gone, &kept, |at, power| {
            powers += (turned[at.x as usize] & bit(at.y as usize) == 0) as u32;
            if let Some(step) = step.as_deref_mut() {
                step.fired.push((at, power));
            }
        });
        // One that turns into something still counts.
        let points = POINTS * (n + powers) * count(&gone);
        self.points += points;
        if let Some(step) = step.as_deref_mut() {
            let hit = (0..WIDE).flat_map(|x| (0..HIGH).filter(move |&y| gone[x] & bit(y) != 0).map(move |y| spot(x, y)));
            step.uncovered = hit.map(|at| (at, self.layers(at))).filter(|u| u.1 > 0).map(|(at, n)| (at, n - 1)).collect();
        }
        self.uncover(&gone);
        (0..WIDE).for_each(|x| gone[x] &= !kept[x]);
        made.iter().for_each(|&(at, power)| self.set_power(at, power));
        if let Some(step) = step.as_deref_mut() {
            step.gone = (0..WIDE).flat_map(|x| (0..HIGH).filter(move |&y| gone[x] & bit(y) != 0).map(move |y| spot(x, y))).collect();
            step.made = made;
            step.points = points;
        }

        for x in 0..WIDE {
            // From the top, so those below keep their places.
            let mut gone = gone[x];
            while gone != 0 {
                let at = 31 - gone.leading_zeros();
                let below = (1 << at) - 1;
                for column in [&mut self.colors[x], &mut self.powers[x]] {
                    *column = *column & below | *column >> BITS & !below;
                }
                gone &= below;
            }
        }
        for x in 0..setup.columns {
            for y in self.height(x)..setup.rows {
                let color = setup.next(self.used);
                self.colors[x] |= (color as u32) << (BITS * y);
                self.used += 1;
                if let Some(step) = step.as_deref_mut() {
                    step.new.push((spot(x, y), color));
                }
            }
        }
        true
    }

    /// Whether two tiles of different colors are there to trade, or two power-ups.
    fn can_trade(&self, swap: Swap) -> bool {
        let (a, b) = (self.color(swap.at), self.color(swap.other()));
        a != 0 && b != 0 && (a != b || self.both_powers(swap))
    }

    fn both_powers(&self, swap: Swap) -> bool {
        self.power(swap.at).is_some() && self.power(swap.other()).is_some()
    }

    /// Every swap that does something.
    pub fn swaps(&self) -> impl Iterator<Item = Swap> + '_ {
        let spots = (0..WIDE).flat_map(|x| (0..self.height(x)).map(move |y| spot(x, y)));
        spots.flat_map(|at| [false, true].map(|up| Swap { at, up })).filter(|&swap| self.works(swap))
    }

    /// Whether a swap puts either tile in a line, or has a prism or two power-ups. Only the squares near
    /// the two of them matter.
    fn works(&self, swap: Swap) -> bool {
        if !self.can_trade(swap) {
            return false;
        }
        let ends = [swap.at, swap.other()];
        if ends.iter().any(|&at| self.color(at) == PRISM) || self.both_powers(swap) {
            return true;
        }
        let mut next = *self;
        next.trade(swap);
        ends.into_iter().any(|Spot { x, y }| {
            let (x, y) = (x as usize, y as usize);
            let color = next.colors[x] >> (BITS * y) & 7;
            // How many the same there are in a row, on both sides together.
            let up = (y + 1..HIGH).take_while(|&y| next.colors[x] >> (BITS * y) & 7 == color).count();
            let down = (0..y).rev().take_while(|&y| next.colors[x] >> (BITS * y) & 7 == color).count();
            let same = |&x: &usize| next.colors[x] >> (BITS * y) & 7 == color;
            up + down >= 2 || (x + 1..WIDE).take_while(same).count() + (0..x).rev().take_while(same).count() >= 2
        })
    }

    /// What's left after a swap, with every chain reaction. `None` if it isn't allowed.
    pub fn after(&self, swap: Swap, setup: &Setup) -> Option<Board> {
        if !self.works(swap) {
            return None;
        }
        let mut next = *self;
        next.trade(swap);
        next.advance(setup, Some(swap), 1, None);
        let mut n = 2;
        while next.advance(setup, None, n, None) {
            n += 1;
        }
        Some(next)
    }

    /// How good a swap looks, going only by what's on the board: what goes at once, what it makes, and above
    /// all what it uncovers.
    pub fn value(&self, swap: Swap, setup: &Setup) -> u32 {
        let mut next = *self;
        next.trade(swap);
        let mut step = Step::default();
        next.advance(setup, Some(swap), 1, Some(&mut step));
        step.points + 8 * POINTS * step.made.len() as u32 + 40 * POINTS * step.uncovered.len() as u32
    }

    /// What happens at each step of a swap: the lines it makes, then any that falling makes.
    pub fn chain(&self, swap: Swap, setup: &Setup) -> Vec<Step> {
        let mut steps = Vec::new();
        if !self.works(swap) {
            return steps;
        }
        let mut next = *self;
        next.trade(swap);
        loop {
            let mut step = Step::default();
            let n = steps.len() as u32 + 1;
            if !next.advance(setup, (n == 1).then_some(swap), n, Some(&mut step)) {
                return steps;
            }
            steps.push(step);
        }
    }
}

/// The lowest bit of each prism.
const fn prisms(column: u32) -> u32 {
    column & column >> 1 & column >> 2 & LOW
}
