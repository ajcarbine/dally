//! Kinds of bricks, and what they can hold.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain = 0,
    /// Goes off when it breaks, and hits the bricks around it.
    Burst = 1,
    /// Can't be broken, and doesn't have to be. (One does give way in the end if
    /// a ball is stuck behind it.)
    Solid = 2,
    /// Slides along its row.
    Mover = 3,
}

/// What the paddle can catch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    /// A wider paddle, for a while.
    Wide = 1,
    /// Slower balls, for a while.
    Slow = 2,
    /// One more ball left.
    Extra = 3,
    /// Up to three balls in play.
    Split = 4,
    /// The top goes back up a row.
    Raise = 5,
}

impl Power {
    pub const ALL: [Power; 5] = [Power::Wide, Power::Slow, Power::Extra, Power::Split, Power::Raise];

    pub fn from(n: u8) -> Option<Power> {
        Power::ALL.into_iter().find(|&p| p as u8 == n)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brick {
    pub kind: Kind,
    /// Hits it still takes, from 1 to 3.
    pub hits: u8,
    pub holds: Option<Power>,
}

impl Brick {
    /// From a layout. `tough` is the most hits it can take.
    pub fn parse(c: u8, tough: u8) -> Option<Brick> {
        let (kind, hits) = match c {
            b'1'..=b'3' => (Kind::Plain, c - b'0'),
            b'*' => (Kind::Burst, 1),
            b'#' => (Kind::Solid, 1),
            b'~' => (Kind::Mover, 1),
            b'=' => (Kind::Mover, 2),
            _ => return None,
        };
        Some(Brick { kind, hits: hits.min(tough), holds: None })
    }

    /// After one more hit. `None` if that breaks it.
    pub(crate) fn hit(self) -> Option<Brick> {
        match self.kind {
            Kind::Solid => Some(self),
            _ => (self.hits > 1).then(|| Brick { hits: self.hits - 1, ..self }),
        }
    }

    pub(crate) fn worn_from(self, whole: Brick) -> bool {
        self.hits <= whole.hits && Brick { hits: whole.hits, ..self } == whole
    }

    /// One byte: hits, then kind, then what it holds. 0 is no brick.
    pub fn pack(brick: Option<Brick>) -> u8 {
        brick.map_or(0, |b| b.hits | (b.kind as u8) << 2 | b.holds.map_or(0, |p| p as u8) << 4)
    }

    pub(crate) fn unpack(byte: u8) -> Option<Option<Brick>> {
        if byte == 0 {
            return Some(None);
        }
        let kind = [Kind::Plain, Kind::Burst, Kind::Solid, Kind::Mover][(byte >> 2 & 3) as usize];
        let holds = match byte >> 4 {
            0 => None,
            n => Some(Power::from(n)?),
        };
        let hits = byte & 3;
        (hits > 0).then_some(Some(Brick { kind, hits, holds }))
    }
}
