//! Board geometry. Squares are numbered 0..81 in reading order. Houses are
//! numbered 0..9 for rows, 9..18 for columns and 18..27 for boxes.

/// Digit in each square, 0 for empty.
pub type Values = [u8; 81];
/// Set of digits in each square: bit `d - 1` is digit `d`.
pub type Marks = [u16; 81];

pub const ALL: u16 = 0x1ff;

pub const fn bit(digit: u8) -> u16 {
    1 << (digit - 1)
}

/// The digits in a set, in ascending order.
pub fn digits(set: u16) -> impl Iterator<Item = u8> {
    (1..=9).filter(move |&d| set & bit(d) != 0)
}

pub const HOUSES: [[usize; 9]; 27] = {
    let mut h = [[0; 9]; 27];
    let mut i = 0;
    while i < 9 {
        let mut j = 0;
        while j < 9 {
            h[i][j] = i * 9 + j;
            h[9 + i][j] = j * 9 + i;
            h[18 + i][j] = (i / 3 * 3 + j / 3) * 9 + i % 3 * 3 + j % 3;
            j += 1;
        }
        i += 1;
    }
    h
};

pub const fn row(cell: usize) -> usize {
    cell / 9
}
pub const fn col(cell: usize) -> usize {
    9 + cell % 9
}
pub const fn square(cell: usize) -> usize {
    18 + cell / 27 * 3 + cell % 9 / 3
}

/// Whether two different squares share a row, column, or box.
pub const fn sees(a: usize, b: usize) -> bool {
    a != b && (row(a) == row(b) || col(a) == col(b) || square(a) == square(b))
}

pub const PEERS: [[usize; 20]; 81] = {
    let mut p = [[0; 20]; 81];
    let mut a = 0;
    while a < 81 {
        let (mut b, mut n) = (0, 0);
        while b < 81 {
            if sees(a, b) {
                p[a][n] = b;
                n += 1;
            }
            b += 1;
        }
        a += 1;
    }
    p
};

/// What the rules alone allow in each empty square. Filled squares are empty sets.
pub fn candidates(values: &Values) -> Marks {
    std::array::from_fn(|c| {
        if values[c] != 0 {
            return 0;
        }
        PEERS[c].iter().filter(|&&p| values[p] != 0).fold(ALL, |set, &p| set & !bit(values[p]))
    })
}
