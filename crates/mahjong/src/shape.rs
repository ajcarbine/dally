//! The shapes a stack can have, read from `shapes.txt`.

use std::sync::LazyLock;

/// Where a tile sits. `x` and `y` count half tiles, and `z` is the layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spot {
    pub x: u8,
    pub y: u8,
    pub z: u8,
}

impl Spot {
    /// Whether the two would share space if they were on the same layer.
    pub fn overlaps(self, other: Spot) -> bool {
        self.x.abs_diff(other.x) < 2 && self.y.abs_diff(other.y) < 2
    }
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub name: String,
    pub spots: Vec<Spot>,
}

/// Every shape, in the order of the file.
pub fn shapes() -> &'static [Shape] {
    static SHAPES: LazyLock<Vec<Shape>> =
        LazyLock::new(|| parse(include_str!("shapes.txt")).expect("the tests read this file"));
    &SHAPES
}

fn parse(text: &str) -> Option<Vec<Shape>> {
    let mut shapes: Vec<Shape> = Vec::new();
    let mut z = 0;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(name) = line.strip_prefix('#') {
            shapes.push(Shape { name: name.trim().into(), spots: Vec::new() });
            z = 0;
        } else if line == "+" {
            z += 1;
        } else {
            let mut words = line.split_whitespace();
            let y = halves(words.next()?)?;
            for run in words {
                let (start, count) = run.split_once('x')?;
                let start = halves(start)?;
                let tiles = (0..count.parse().ok()?).map(|i: u8| Spot { x: start + 2 * i, y, z });
                shapes.last_mut()?.spots.extend(tiles);
            }
        }
    }
    Some(shapes)
}

/// "3" or "3.5", in halves.
fn halves(s: &str) -> Option<u8> {
    let n = s.parse::<f32>().ok()? * 2.0;
    (n.fract() == 0.0 && (0.0..100.0).contains(&n)).then_some(n as u8)
}
