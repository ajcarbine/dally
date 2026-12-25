//! Fills a grid at random with every sign showing, then takes away numbers and
//! signs for as long as the level's techniques can still solve what's left.
//! Numbers go first, which leaves most of the work to the signs. In a random
//! order, the bigger grids ended up with more numbers than signs. In Adjacent, a
//! gap with no bar is a clue too, so only numbers are taken away.

use crate::rules::{numbers, Mode, Rules, Sign};
use crate::solver::{Level, Solver};
use dally_rng::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub rules: Rules,
    pub level: Level,
    /// 0 where the player has to work it out.
    pub givens: Vec<u8>,
    pub solution: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Clue {
    Number(usize),
    Sign(Sign),
}

/// A puzzle that needs exactly this level.
pub fn generate(size: usize, mode: Mode, level: Level, rng: &mut Rng) -> Puzzle {
    loop {
        let solution = full_grid(size, rng);
        let (rules, givens) = dig(Rules::new(size, mode, &solution), &solution, level, rng);
        if level.easier().is_none_or(|l| !Solver::new(&rules, &givens).run(l.hardest(mode))) {
            return Puzzle { rules, level, givens, solution };
        }
    }
}

fn dig(mut rules: Rules, solution: &[u8], level: Level, rng: &mut Rng) -> (Rules, Vec<u8>) {
    let (size, hardest) = (rules.size, level.hardest(rules.mode()));
    let mut givens = solution.to_vec();
    let mut clues: Vec<Clue> = (0..size * size).map(Clue::Number).collect();
    clues.extend(rules.signs.iter().map(|&s| Clue::Sign(s)));
    shuffle(&mut clues, rng);
    clues.sort_by_key(|c| matches!(c, Clue::Sign(_)));
    // A few numbers to start from, so Easy doesn't feel sparse.
    let fewest = if level == Level::Easy { size - 2 } else { 0 };
    let mut left = size * size;
    for clue in clues {
        if matches!(clue, Clue::Number(_)) && left == fewest {
            continue;
        }
        let before = (rules.clone(), givens.clone());
        match clue {
            Clue::Number(c) => givens[c] = 0,
            Clue::Sign(s) => rules.signs.retain(|&t| t != s),
        }
        if !Solver::new(&rules, &givens).run(hardest) {
            (rules, givens) = before;
        } else if matches!(clue, Clue::Number(_)) {
            left -= 1;
        }
    }
    (rules, givens)
}

fn full_grid(size: usize, rng: &mut Rng) -> Vec<u8> {
    fn fill(empty: &Rules, values: &mut [u8], rng: &mut Rng) -> bool {
        // Most constrained square first keeps the search short.
        let marks = empty.candidates(values);
        let open = (0..values.len()).filter(|&c| values[c] == 0);
        let Some(cell) = open.min_by_key(|&c| marks[c].count_ones()) else { return true };
        let mut options: Vec<u8> = numbers(marks[cell]).collect();
        shuffle(&mut options, rng);
        for number in options {
            values[cell] = number;
            if fill(empty, values, rng) {
                return true;
            }
        }
        values[cell] = 0;
        false
    }
    let mut values = vec![0; size * size];
    assert!(fill(&Rules { size, ..Rules::default() }, &mut values, rng), "an empty grid can always be filled");
    values
}

fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below(i + 1));
    }
}
