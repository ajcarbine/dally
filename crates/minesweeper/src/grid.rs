//! Tile adjacency. Tatham's current mines.c abstracts the board as a list of
//! tiles with neighbor lists, so other tilings can be added later without
//! touching the solver. For now we provide the classic square grid.

#[derive(Clone, Debug)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    offsets: Vec<usize>,
    neighbors: Vec<usize>,
}

impl Grid {
    pub fn square(width: usize, height: usize) -> Self {
        assert!(width > 0 && height > 0);
        let mut offsets = Vec::with_capacity(width * height + 1);
        let mut neighbors = Vec::with_capacity(width * height * 8);
        offsets.push(0);
        for y in 0..height as isize {
            for x in 0..width as isize {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
                            neighbors.push(ny as usize * width + nx as usize);
                        }
                    }
                }
                offsets.push(neighbors.len());
            }
        }
        Grid { width, height, offsets, neighbors }
    }

    pub fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn neighbors(&self, tile: usize) -> &[usize] {
        &self.neighbors[self.offsets[tile]..self.offsets[tile + 1]]
    }

    pub fn is_neighbor(&self, a: usize, b: usize) -> bool {
        self.neighbors(a).contains(&b)
    }
}
