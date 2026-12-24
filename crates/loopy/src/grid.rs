//! A board as a graph: dots, the edges between them, and the faces they go around.
//! Everything else works on this, so it's all the same whatever the pattern.

use crate::tiling::{area, cut, inside, middle, Kind, Poly, P};

/// What a board is cut from, and how big. The same shape always gives the same grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub kind: Kind,
    /// In tenths of an edge.
    pub w: u16,
    pub h: u16,
    /// Which part of the pattern, for one that never repeats. Otherwise 0.
    pub patch: u16,
}

const SIDES: std::ops::RangeInclusive<u16> = 20..=300;

impl Shape {
    /// One of the three sizes the game offers. A tall board is for a tall screen.
    pub fn sized(kind: Kind, size: usize, tall: bool, patch: u16) -> Self {
        let (short, long) = kind.sizes()[size.min(2)];
        let (w, h) = if tall { (short, long) } else { (long, short) };
        Shape { kind, w, h, patch: if kind.aperiodic() { patch } else { 0 } }
    }
    /// Which of the three it is. `None` if it's another, as when the sizes have changed since.
    pub fn size(&self) -> Option<usize> {
        let sides = (self.w.min(self.h), self.w.max(self.h));
        self.kind.sizes().iter().position(|&s| s == sides)
    }
}

impl Kind {
    /// Short side, then long, in tenths of an edge.
    fn sizes(self) -> [(u16, u16); 3] {
        match self {
            Kind::Squares => [(70, 70), (100, 100), (100, 140)],
            Kind::Triangular => [(60, 60), (75, 90), (85, 120)],
            Kind::Honeycomb => [(90, 90), (125, 130), (125, 180)],
            Kind::SnubSquare => [(70, 70), (95, 100), (100, 140)],
            Kind::Cairo => [(75, 75), (95, 100), (100, 140)],
            Kind::GreatHexagonal => [(75, 85), (105, 110), (110, 135)],
            Kind::Octagonal => [(100, 100), (125, 130), (125, 180)],
            Kind::Kites => [(75, 80), (95, 105), (105, 140)],
            Kind::Floret => [(95, 100), (120, 130), (125, 180)],
            Kind::Dodecagonal => [(120, 125), (155, 160), (155, 200)],
            Kind::GreatDodecagonal => [(120, 135), (145, 150), (145, 200)],
            Kind::PenroseKites => [(80, 80), (100, 110), (105, 150)],
            Kind::PenroseRhombs => [(75, 75), (95, 100), (100, 140)],
            Kind::GreatGreatDodecagonal => [(134, 135), (150, 160), (150, 205)],
            Kind::Kagome => [(75, 80), (95, 100), (95, 140)],
            Kind::CompassDodecagonal => [(120, 120), (150, 150), (150, 190)],
            Kind::Hats => [(135, 145), (145, 175), (150, 230)],
            Kind::Spectres => [(85, 95), (110, 130), (115, 185)],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub dots: [usize; 2],
    /// The faces either side. Off the board is one more face, after the rest.
    pub faces: [usize; 2],
}

/// Two edges in a row, around a face and around a dot.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub edges: [usize; 2],
    pub face: usize,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub dots: Vec<usize>,
    /// Edge `i` goes from dot `i` to the next.
    pub edges: Vec<usize>,
    /// Corner `i` is at dot `i`, with the edges before it and after it.
    pub corners: Vec<usize>,
    /// Where its number goes, and how far that is from the nearest edge.
    pub middle: P,
    pub room: f64,
}

#[derive(Clone, Debug)]
pub struct Dot {
    pub at: P,
    /// Going around it. Corner `i` is between the edge before `i` and edge `i`.
    pub edges: Vec<usize>,
    pub corners: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub shape: Shape,
    pub dots: Vec<Dot>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
    pub corners: Vec<Corner>,
}

impl Grid {
    /// `None` if the size is out of range.
    pub fn new(shape: Shape) -> Option<Self> {
        if !SIDES.contains(&shape.w) || !SIDES.contains(&shape.h) {
            return None;
        }
        let mut polys = cut(shape.kind, shape.w as f64 / 10.0, shape.h as f64 / 10.0, shape.patch);
        // From the top, left to right, so neighbors are close in the list too.
        let key = |poly: &Poly| {
            let at = middle(poly);
            ((at.y * 1000.0).round() as i64, (at.x * 1000.0).round() as i64)
        };
        polys.sort_by_key(key);
        let grid = Self::trim(shape, polys);
        (!grid.faces.is_empty()).then_some(grid)
    }

    /// Off the board, as a face.
    pub fn outside(&self) -> usize {
        self.faces.len()
    }

    /// Keep one piece with a single line around it, so a loop can go all the way around.
    fn trim(shape: Shape, mut polys: Vec<Poly>) -> Self {
        loop {
            let grid = Self::join(shape, &polys);
            // The largest group of faces that share edges.
            let mut group = vec![usize::MAX; polys.len()];
            for start in 0..polys.len() {
                if group[start] != usize::MAX {
                    continue;
                }
                group[start] = start;
                let mut queue = vec![start];
                while let Some(f) = queue.pop() {
                    for &e in &grid.faces[f].edges {
                        for g in grid.edges[e].faces {
                            if g < polys.len() && group[g] == usize::MAX {
                                group[g] = start;
                                queue.push(g);
                            }
                        }
                    }
                }
            }
            let size = |g: usize| group.iter().filter(|&&x| x == g).count();
            let largest = (0..polys.len()).max_by_key(|&g| (size(g), polys.len() - g)).unwrap_or(0);
            let mut keep: Vec<bool> = group.iter().map(|&g| g == largest).collect();
            if keep.iter().all(|&k| k) {
                // A tile that hangs on by one edge, and doesn't have company, only looks untidy.
                // Squares and the like never do. And where two only touch at a dot, one goes.
                let inner = |f: usize| grid.faces[f].edges.iter().filter(|&&e| !grid.edges[e].faces.contains(&grid.outside())).count();
                // Counted from the edges: a dot like that is in two parts, and only lists one.
                let mut rim = vec![0; grid.dots.len()];
                for edge in grid.edges.iter().filter(|e| e.faces.contains(&grid.outside())) {
                    edge.dots.iter().for_each(|&d| rim[d] += 1);
                }
                if let Some(d) = rim.iter().position(|&n| n > 2) {
                    let touching = (0..polys.len()).filter(|&f| grid.faces[f].dots.contains(&d));
                    let worst = touching.min_by_key(|&f| inner(f)).expect("a dot has a face");
                    keep[worst] = false;
                } else if polys.len() > 2 {
                    keep = (0..polys.len()).map(|f| inner(f) > 1).collect();
                }
            }
            if keep.iter().all(|&k| k) {
                return grid;
            }
            let mut at = 0..;
            polys.retain(|_| keep[at.next().expect("endless")]);
        }
    }

    fn join(shape: Shape, polys: &[Poly]) -> Self {
        let mut at: Vec<P> = Vec::new();
        let mut edges: Vec<Edge> = Vec::new();
        let mut faces: Vec<Face> = Vec::new();
        // The edges at each dot, so far.
        let mut near: Vec<Vec<usize>> = Vec::new();
        let outside = polys.len();
        for (f, poly) in polys.iter().enumerate() {
            debug_assert!(area(poly) > 0.0);
            let dots: Vec<usize> = poly
                .iter()
                .map(|&q| {
                    at.iter().position(|&d| (d.x - q.x).abs() < 1e-3 && (d.y - q.y).abs() < 1e-3).unwrap_or_else(|| {
                        at.push(q);
                        near.push(Vec::new());
                        at.len() - 1
                    })
                })
                .collect();
            let around = (0..dots.len())
                .map(|i| {
                    let (a, b) = (dots[i], dots[(i + 1) % dots.len()]);
                    if let Some(&e) = near[a].iter().find(|&&e| edges[e].dots.contains(&b)) {
                        edges[e].faces[1] = f;
                        return e;
                    }
                    edges.push(Edge { dots: [a, b], faces: [f, outside] });
                    near[a].push(edges.len() - 1);
                    near[b].push(edges.len() - 1);
                    edges.len() - 1
                })
                .collect();
            let (middle, room) = roomiest(poly);
            faces.push(Face { dots, edges: around, corners: Vec::new(), middle, room });
        }
        let mut corners = Vec::new();
        for f in &mut faces {
            let n = f.dots.len();
            f.corners = (0..n).map(|i| corners.len() + i).collect();
            let face = edges[f.edges[0]].faces;
            let face = if f.edges.iter().all(|&e| edges[e].faces.contains(&face[0])) { face[0] } else { face[1] };
            corners.extend((0..n).map(|i| Corner { edges: [f.edges[(i + n - 1) % n], f.edges[i]], face }));
        }
        // Around a dot, each face's edge in follows its edge out.
        let mut corners_at: Vec<Vec<usize>> = vec![Vec::new(); at.len()];
        for f in &faces {
            for (&d, &c) in f.dots.iter().zip(&f.corners) {
                corners_at[d].push(c);
            }
        }
        let dots = at
            .iter()
            .enumerate()
            .map(|(d, &at)| {
                let mine = &corners_at[d];
                // Start after a gap, if there is one.
                let out = |c: usize| corners[c].edges[1];
                let is_first = |c: &&usize| edges[out(**c)].faces.contains(&outside) && !mine.iter().any(|&o| corners[o].edges[0] == out(**c));
                let first = *mine.iter().find(is_first).unwrap_or(&mine[0]);
                let mut around = vec![out(first)];
                let mut turns = Vec::new();
                let mut c = first;
                loop {
                    turns.push(c);
                    let next = corners[c].edges[0];
                    if next == around[0] {
                        break;
                    }
                    around.push(next);
                    match mine.iter().find(|&&o| corners[o].edges[1] == next) {
                        Some(&o) => c = o,
                        None => {
                            // The corner off the board.
                            corners.push(Corner { edges: [around[0], next], face: outside });
                            turns.push(corners.len() - 1);
                            break;
                        }
                    }
                }
                turns.rotate_right(1);
                Dot { at, edges: around, corners: turns }
            })
            .collect();
        Grid { shape, dots, edges, faces, corners }
    }
}

/// The point in a polygon that's farthest from its edges, and how far that is. The average of
/// the corners is no good for hats, whose own is close to an edge.
fn roomiest(poly: &[P]) -> (P, f64) {
    let room = |q: P| {
        let mut least = f64::MAX;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let (ab, aq) = (b - a, q - a);
            let t = ((aq.x * ab.x + aq.y * ab.y) / (ab.x * ab.x + ab.y * ab.y)).clamp(0.0, 1.0);
            least = least.min(q.far(a + ab * t));
        }
        if inside(poly, q) { least } else { -least }
    };
    let mut best = middle(poly);
    let mut step = 0.4;
    // Look around for somewhere better, closer and closer.
    while step > 0.005 {
        let mut around = (0..8).map(|k| best + P { x: [1.0, 0.7, 0.0, -0.7][k % 4], y: [0.0, 0.7, 1.0, 0.7][k % 4] } * if k < 4 { step } else { -step });
        // Clearly better, or rounding would decide between two that are as good.
        match around.find(|&q| room(q) > room(best) + 1e-4) {
            Some(q) => best = q,
            None => step /= 2.0,
        }
    }
    (best, room(best))
}
