//! The tray, where each block can slide, and every layout packed into one number.

/// The most squares any tray has.
pub const MOST: usize = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Small,
    Tall,
    Wide,
    /// The one to get out. There's one in every puzzle, and its shape is up to the tray.
    Main,
}

pub const KINDS: [Kind; 4] = [Kind::Small, Kind::Tall, Kind::Wide, Kind::Main];

impl Kind {
    pub fn from_u8(n: u8) -> Option<Self> {
        KINDS.get(n as usize).copied()
    }
}

/// What stays put for a whole puzzle: the tray, its opening, and the shape of the main block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tray {
    /// Squares across and down.
    pub size: (usize, usize),
    /// The main block's squares across and down.
    pub main: (usize, usize),
    /// The opening is in the bottom, as wide as the main block. This is the first column of it.
    pub opening: usize,
}

/// Which squares have which kind of block. Two boards that only swap blocks of the same kind are
/// the same layout. Each square has two bits: one more than the kind at the top left of a block,
/// and 0 for the rest of the block, or if it's empty. Past those is where the main block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout(pub(crate) u64);

const MAIN: u32 = 2 * MOST as u32;
/// The lower bit of each square.
const LOWER: u64 = 0x5555_5555_5555_5555 & ((1 << MAIN) - 1);

impl Layout {
    pub(crate) fn main(self) -> usize {
        (self.0 >> MAIN) as usize
    }

    /// The top left squares of the small, tall, and wide blocks, as one bit each.
    fn corners(self) -> [u32; 3] {
        let (low, high) = (self.0 & LOWER, self.0 >> 1 & LOWER);
        [squeeze(low & !high), squeeze(high & !low), squeeze(high & low)]
    }

    /// This, with a block of this kind moved.
    pub(crate) fn slid(self, kind: Kind, from: usize, to: usize) -> Self {
        Layout(match kind {
            Kind::Main => self.0 ^ ((from ^ to) as u64) << MAIN,
            _ => self.0 ^ (kind as u64 + 1) << (2 * from) ^ (kind as u64 + 1) << (2 * to),
        })
    }
}

/// Every other bit, side by side.
fn squeeze(mut x: u64) -> u32 {
    for (shift, keep) in [(1, 0x3333_3333_3333_3333), (2, 0x0F0F_0F0F_0F0F_0F0F), (4, 0x00FF_00FF_00FF_00FF), (8, 0x0000_FFFF_0000_FFFF), (16, 0x0000_0000_FFFF_FFFF)] {
        x = (x | x >> shift) & keep;
    }
    x as u32
}

/// The squares in a set of them, first to last.
fn each(mut squares: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let first = (squares != 0).then(|| squares.trailing_zeros() as usize);
        squares &= squares.wrapping_sub(1);
        first
    })
}

/// Everywhere one block can get to without moving another, nearest first. It starts with where the
/// block is. With each is the place before it on the way there, as an index into this.
#[derive(Clone, Debug)]
pub struct Slides(Vec<(usize, usize)>);

impl Slides {
    pub fn stops(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.0.iter().copied()
    }
    /// Apart from where it is.
    pub fn ends(&self) -> impl Iterator<Item = usize> + '_ {
        self.stops().skip(1).map(|(at, _)| at)
    }
}

impl Tray {
    /// `None` if there's no such tray, or the main block doesn't fit in it.
    pub fn new(size: (usize, usize), main: (usize, usize), opening: usize) -> Option<Self> {
        let ok = (1..=8).contains(&size.0) && (1..=8).contains(&size.1) && size.0 * size.1 <= MOST;
        let fits = main.0 >= 1 && main.1 >= 1 && opening + main.0 <= size.0 && main.1 < size.1;
        (ok && fits).then_some(Tray { size, main, opening })
    }

    pub fn squares(&self) -> usize {
        self.size.0 * self.size.1
    }
    /// Where the top left of the main block is once it's at the opening.
    pub fn goal(&self) -> usize {
        (self.size.1 - self.main.1) * self.size.0 + self.opening
    }
    /// Where it is once it's out: one more down. Only it can go there, and only straight down.
    pub fn out(&self) -> usize {
        self.goal() + self.size.0
    }
    /// Squares across and down.
    pub fn shape(&self, kind: Kind) -> (usize, usize) {
        match kind {
            Kind::Small => (1, 1),
            Kind::Tall => (1, 2),
            Kind::Wide => (2, 1),
            Kind::Main => self.main,
        }
    }

    fn all(&self) -> u32 {
        (1 << self.squares()) - 1
    }
    /// The first `n` columns.
    fn columns(&self, n: usize) -> u32 {
        (0..self.size.1).fold(0, |set, y| set | ((1 << n) - 1) << (y * self.size.0))
    }
    /// The squares it covers with its top left at each of these.
    fn cover(&self, kind: Kind, corners: u32) -> u32 {
        let (w, h) = self.shape(kind);
        let row = (0..w).fold(0, |set, x| set | corners << x);
        (0..h).fold(0, |set, y| set | row << (y * self.size.0))
    }
    /// Where its top left can be, to only cover these squares.
    fn room(&self, kind: Kind, free: u32) -> u32 {
        let (w, h) = self.shape(kind);
        let row = (0..w).fold(self.columns(self.size.0 + 1 - w), |set, x| set & free >> x);
        (0..h).fold(row, |set, y| set & row >> (y * self.size.0))
    }
    /// These squares, and those beside them that are in `room`.
    fn spread(&self, from: u32, room: u32) -> u32 {
        let (w, first) = (self.size.0, self.columns(1));
        let sides = (from << 1 & !first) | (from & !first) >> 1;
        from | (sides | from << w | from >> w) & room
    }

    /// The squares it covers with its top left at `at`. `None` if that's partly off the tray.
    pub fn covers(&self, kind: Kind, at: usize) -> Option<impl Iterator<Item = usize>> {
        let fits = at < self.squares() && self.room(kind, self.all()) >> at & 1 == 1;
        fits.then(|| each(self.cover(kind, 1 << at)))
    }

    /// The blocks as a layout. `None` if any overlap or are off the tray, or there isn't exactly one
    /// main block.
    pub fn layout(&self, blocks: impl IntoIterator<Item = (Kind, usize)>) -> Option<Layout> {
        let (mut bits, mut taken, mut main) = (0, 0, None);
        for (kind, at) in blocks {
            let squares = self.covers(kind, at)?.fold(0u32, |set, c| set | 1 << c);
            if squares & taken != 0 {
                return None;
            }
            taken |= squares;
            match kind {
                Kind::Main if main.is_some() => return None,
                Kind::Main => main = Some(at),
                _ => bits |= (kind as u64 + 1) << (2 * at),
            }
        }
        Some(Layout(bits | (main? as u64) << MAIN))
    }

    /// Each block's kind and top left, in reading order.
    pub fn blocks(&self, layout: Layout) -> Vec<(Kind, usize)> {
        let kind = |at| if at == layout.main() { Some(Kind::Main) } else { Kind::from_u8(((layout.0 >> (2 * at) & 3) as u8).checked_sub(1)?) };
        (0..self.squares()).filter_map(|at| Some((kind(at)?, at))).collect()
    }

    fn free(&self, layout: Layout) -> u32 {
        let [small, tall, wide] = layout.corners();
        self.all() & !(small | tall | tall << self.size.0 | wide | wide << 1 | self.cover(Kind::Main, 1 << layout.main()))
    }
    pub fn empty(&self, layout: Layout) -> usize {
        self.free(layout).count_ones() as usize
    }

    /// Whether the main block can go straight down and out, from the opening or from above it.
    pub fn way_is_clear(&self, layout: Layout) -> bool {
        self.clear(layout.main(), self.free(layout))
    }
    fn clear(&self, main: usize, free: u32) -> bool {
        main % self.size.0 == self.opening && self.below(main) & !free == 0
    }
    /// The squares between the main block and the bottom, when it's in line with the opening.
    fn below(&self, main: usize) -> u32 {
        let columns = self.columns(self.main.0) << self.opening;
        columns & !((1 << (main + self.main.1 * self.size.0)) - 1)
    }

    pub fn slides(&self, layout: Layout, kind: Kind, at: usize) -> Slides {
        let free = self.free(layout) | self.cover(kind, 1 << at);
        let room = self.room(kind, free);
        let mut stops = vec![(at, 0)];
        let (mut seen, mut next) = (1u32 << at, 0);
        while next < stops.len() {
            let new = self.spread(1 << stops[next].0, room) & !seen;
            seen |= new;
            stops.extend(each(new).map(|to| (to, next)));
            next += 1;
        }
        if kind == Kind::Main && self.way_is_clear(layout) {
            let opening = stops.iter().position(|s| s.0 == self.goal()).expect("nothing is in the way");
            stops.push((self.out(), opening));
        }
        Slides(stops)
    }

    /// From out to the opening, the way it came.
    pub(crate) fn back_in(&self) -> Slides {
        Slides(vec![(self.out(), 0), (self.goal(), 0)])
    }
}

/// What it takes to go through a great many layouts of one tray, worked out once.
pub(crate) struct Mover {
    tray: Tray,
    all: u32,
    first: u32,
    /// Where each kind fits in an empty tray.
    room: [u32; 4],
    /// What the main block covers, wherever it is.
    main: [u32; MOST],
    /// Where it can go straight out from, and the squares that have to be empty for that.
    out: Vec<(usize, u32)>,
}

impl Mover {
    pub fn new(tray: Tray) -> Self {
        let mut main = [0; MOST];
        (0..tray.squares()).for_each(|at| main[at] = tray.cover(Kind::Main, 1 << at) & tray.all());
        let out = (0..=tray.goal()).filter(|at| at % tray.size.0 == tray.opening).map(|at| (at, tray.below(at))).collect();
        Mover { tray, all: tray.all(), first: tray.columns(1), room: KINDS.map(|k| tray.room(k, tray.all())), main, out }
    }

    /// Whether only the last move is left.
    pub fn done(&self, layout: Layout) -> bool {
        let main = layout.main();
        self.out.iter().any(|&(at, below)| at == main && below & !self.tray.free(layout) == 0)
    }

    /// Every layout one move away. A move is one block sliding any distance, around corners too.
    #[inline]
    pub fn next(&self, layout: Layout, mut found: impl FnMut(Layout)) {
        let w = self.tray.size.0;
        let corners = layout.corners();
        let [small, tall, wide] = corners;
        let main = self.main[layout.main()];
        let free = self.all & !(small | tall | tall << w | wide | wide << 1 | main);
        let spread = |x: u32| (x << 1 & !self.first) | (x & !self.first) >> 1 | x << w | x >> w;
        let near = spread(free);

        // A block only moves if it has an empty square beside it.
        for from in each(small & near) {
            // The other squares it can get to are the empty ones that join up with it.
            let mut to = spread(1 << from) & free;
            loop {
                let more = to | spread(to) & free;
                if more == to {
                    break;
                }
                to = more;
            }
            each(to).for_each(|to| found(layout.slid(Kind::Small, from, to)));
        }
        let mut slide = |kind: Kind, from: usize, covers: u32, fits: &dyn Fn(u32) -> u32| {
            let room = fits(free | covers) & self.room[kind as usize];
            let mut to = 1 << from;
            loop {
                let more = to | spread(to) & room;
                if more == to {
                    break;
                }
                to = more;
            }
            each(to & !(1 << from)).for_each(|to| found(layout.slid(kind, from, to)));
        };
        for from in each(tall & (near | near >> w)) {
            slide(Kind::Tall, from, (1 | 1 << w) << from, &|free| free & free >> w);
        }
        for from in each(wide & (near | near >> 1)) {
            slide(Kind::Wide, from, 3 << from, &|free| free & free >> 1);
        }
        if main & near != 0 {
            let (across, down) = self.tray.main;
            slide(Kind::Main, layout.main(), main, &|free| {
                let row = (1..across).fold(free, |set, x| set & free >> x);
                (1..down).fold(row, |set, y| set & row >> (y * w))
            });
        }
    }
}
