//! The tray, packed into one number, and where each block can slide.

/// The tray, in squares. The opening is in the middle of the bottom.
pub const W: usize = 4;
pub const H: usize = 5;
pub const SQUARES: usize = W * H;
/// Where the top left of the large block is once it's at the opening.
pub const GOAL: usize = 13;
/// Where it is once it's out: one more down, halfway through the opening. Only it can go there, and
/// only straight down.
pub const OUT: usize = GOAL + W;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Small,
    Tall,
    Wide,
    Large,
}

pub const KINDS: [Kind; 4] = [Kind::Small, Kind::Tall, Kind::Wide, Kind::Large];

impl Kind {
    pub fn from_u8(n: u8) -> Option<Self> {
        KINDS.get(n as usize).copied()
    }
    /// Squares across and down.
    pub const fn size(self) -> (usize, usize) {
        match self {
            Kind::Small => (1, 1),
            Kind::Tall => (1, 2),
            Kind::Wide => (2, 1),
            Kind::Large => (2, 2),
        }
    }
    /// The squares it covers with its top left at `at`. `None` if that's partly off the tray.
    pub fn squares(self, at: usize) -> Option<impl Iterator<Item = usize>> {
        let (w, h) = self.size();
        let fits = at < SQUARES && at % W + w <= W && at / W + h <= H;
        fits.then(|| (0..h).flat_map(move |y| (0..w).map(move |x| at + y * W + x)))
    }
}

/// Which squares have which kind of block. Two boards that only swap blocks of the same kind are
/// the same layout. Each square has three bits: 0 if it's empty, one more than the kind at a
/// block's top left, and `REST` for the rest of the block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout(pub(crate) u64);

const REST: u64 = 5;
/// The lowest bit of each square.
const ONES: u64 = {
    let (mut ones, mut c) = (0, 0);
    while c < SQUARES {
        ones |= 1 << (c * 3);
        c += 1;
    }
    ones
};

/// For each kind and place: the block as it is in a `Layout`, or 0 if it doesn't fit there.
const PLACED: [[u64; SQUARES]; 4] = {
    let mut placed = [[0; SQUARES]; 4];
    let mut k = 0;
    while k < 4 {
        let (w, h) = KINDS[k].size();
        let mut at = 0;
        while at < SQUARES {
            if at % W + w <= W && at / W + h <= H {
                let mut bits = (k as u64 + 1) << (at * 3);
                let mut n = 1;
                while n < w * h {
                    bits |= REST << ((at + n / w * W + n % w) * 3);
                    n += 1;
                }
                placed[k][at] = bits;
            }
            at += 1;
        }
        k += 1;
    }
    placed
};

/// For each kind and place, the squares beside the block, as the lowest bit of each.
const AROUND: [[u64; SQUARES]; 4] = {
    let mut around = [[0; SQUARES]; 4];
    let mut k = 0;
    while k < 4 {
        let mut at = 0;
        while at < SQUARES {
            let on = filled(PLACED[k][at]);
            let mut c = 0;
            while c < SQUARES {
                if on >> (c * 3) & 1 == 1 {
                    around[k][at] |= if c >= W { 1 << ((c - W) * 3) } else { 0 };
                    around[k][at] |= if c % W > 0 { 1 << ((c - 1) * 3) } else { 0 };
                    around[k][at] |= if c % W + 1 < W { 1 << ((c + 1) * 3) } else { 0 };
                    around[k][at] |= if c + W < SQUARES { 1 << ((c + W) * 3) } else { 0 };
                }
                c += 1;
            }
            around[k][at] &= !on;
            at += 1;
        }
        k += 1;
    }
    around
};

/// The lowest bit of each square that isn't 0.
const fn filled(bits: u64) -> u64 {
    (bits | bits >> 1 | bits >> 2) & ONES
}

/// Everywhere one block can get to without moving another, nearest first. It starts with where the
/// block is. With each is the place before it on the way there, as an index into this.
#[derive(Clone, Copy, Debug)]
pub struct Slides {
    stops: [(u8, u8); 8],
    len: usize,
}

impl Slides {
    pub fn stops(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.stops[..self.len].iter().map(|&(at, from)| (at as usize, from as usize))
    }
    /// Apart from where it is.
    pub fn ends(&self) -> impl Iterator<Item = usize> + '_ {
        self.stops().skip(1).map(|(at, _)| at)
    }

    /// These, with the way out too, past the opening. That's only for the large block.
    pub(crate) fn with_out(mut self) -> Self {
        let opening = self.stops().position(|(at, _)| at == GOAL).expect("it's on the way");
        self.stops[self.len] = (OUT as u8, opening as u8);
        self.len += 1;
        self
    }

    /// From out to the opening, the way it came.
    pub(crate) fn back_in() -> Self {
        let mut stops = [(OUT as u8, 0); 8];
        stops[1] = (GOAL as u8, 0);
        Slides { stops, len: 2 }
    }
}

impl Layout {
    /// `None` if any blocks overlap, or are off the tray.
    pub fn new(blocks: impl IntoIterator<Item = (Kind, usize)>) -> Option<Self> {
        let mut bits = 0;
        for (kind, at) in blocks {
            bits = Layout(bits).with(kind, at)?.0;
        }
        Some(Layout(bits))
    }

    /// This, with one more block. `None` if it doesn't fit there.
    pub fn with(self, kind: Kind, at: usize) -> Option<Self> {
        let placed = *PLACED[kind as usize].get(at)?;
        (placed != 0 && filled(self.0) & filled(placed) == 0).then_some(Layout(self.0 | placed))
    }

    /// Each block's kind and top left, in reading order.
    pub fn blocks(self) -> impl Iterator<Item = (Kind, usize)> {
        (0..SQUARES).filter_map(move |c| Some((Kind::from_u8((self.0 >> (c * 3) & 7).checked_sub(1)? as u8)?, c)))
    }

    pub fn empty(self) -> usize {
        SQUARES - filled(self.0).count_ones() as usize
    }

    /// Whether the large block can go straight down and out, from the opening or from above it.
    pub fn way_is_clear(self) -> bool {
        let Some((_, at)) = self.blocks().find(|b| b.0 == Kind::Large) else { return false };
        let free = |c: usize| filled(self.0) >> (c * 3) & 1 == 0;
        at % W == GOAL % W && (at + 2 * W..SQUARES).step_by(W).all(|c| free(c) && free(c + 1))
    }

    pub fn slides(self, kind: Kind, at: usize) -> Slides {
        let placed = &PLACED[kind as usize];
        let taken = filled(self.0 ^ placed[at]);
        let mut out = Slides { stops: [(at as u8, 0); 8], len: 1 };
        let mut next = 0;
        while next < out.len {
            let c = out.stops[next].0 as usize;
            // A block that fits beside its old place can't have wrapped around, apart from one that's
            // a single square across, so the sides need a look.
            let beside = [(c >= W, c.wrapping_sub(W)), (!c.is_multiple_of(W), c.wrapping_sub(1)), (c % W + 1 < W, c + 1), (c + W < SQUARES, c + W)];
            for (inside, n) in beside {
                if inside && placed[n] != 0 && filled(placed[n]) & taken == 0 && !out.stops[..out.len].iter().any(|s| s.0 == n as u8) {
                    out.stops[out.len] = (n as u8, next as u8);
                    out.len += 1;
                }
            }
            next += 1;
        }
        out
    }

    /// This, with a block of this kind moved.
    pub fn slid(self, kind: Kind, from: usize, to: usize) -> Self {
        let placed = &PLACED[kind as usize];
        Layout(self.0 ^ placed[from] ^ placed[to])
    }

    /// Every layout one move away. A move is one block sliding any distance, around corners too.
    pub fn next(self, mut each: impl FnMut(Layout)) {
        let empty = ONES & !filled(self.0);
        for (kind, from) in self.blocks().filter(|&(kind, at)| AROUND[kind as usize][at] & empty != 0) {
            self.slides(kind, from).ends().for_each(|to| each(self.slid(kind, from, to)));
        }
    }
}
