//! Fills a board at random, then takes squares away for as long as the solver
//! can still finish.

use crate::rules::{narrow, Rules, EMPTY};
use crate::solver::{Level, Solver};
use dally_rng::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub rules: Rules,
    pub level: Level,
    /// Colors printed on the board, 0 for none.
    pub givens: Vec<u8>,
    pub solution: Vec<u8>,
}

/// A puzzle that needs exactly this level.
pub fn generate(rules: &Rules, level: Level, rng: &mut Rng) -> Puzzle {
    let solver = Solver::new(rules);
    loop {
        // Now and then it gets stuck, and starting again is quicker than going back.
        let mut solution = vec![EMPTY; rules.len()];
        if !fill(rules, &mut solution, 0, &mut (rules.len() * 7), rng) {
            continue;
        }
        // Few boards with three colors turn out hard, and filling another takes longer.
        for _ in 0..4 {
            let givens = strip(&solver, &solution, level, rng);
            if solver.level(&givens) == Some(level) {
                return Puzzle { rules: *rules, level, givens, solution };
            }
        }
    }
}

/// Take squares away for as long as the solver can still finish.
fn strip(solver: &Solver, solution: &[u8], level: Level, rng: &mut Rng) -> Vec<u8> {
    let mut order: Vec<usize> = (0..solution.len()).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, rng.below(i + 1));
    }
    let mut givens = solution.to_vec();
    for cell in order {
        givens[cell] = EMPTY;
        // Once this square is back, the rest follow as they did before.
        if !solver.settles(&givens, cell, level) {
            givens[cell] = solution[cell];
        }
    }
    givens
}

/// Fill the board at random from `cell` on, going back whenever a line can't be finished.
fn fill(rules: &Rules, board: &mut [u8], cell: usize, tries: &mut usize, rng: &mut Rng) -> bool {
    if cell == board.len() {
        return rules.twins(board).is_empty();
    }
    for color in draw(rules, board, cell, rng) {
        if *tries == 0 {
            break;
        }
        *tries -= 1;
        board[cell] = color;
        let fits = rules.crowd(board, cell, color).is_empty() && rules.through(cell).into_iter().all(|l| {
            let set = |c: usize| if board[c] == EMPTY { rules.all() } else { 1 << (board[c] - 1) };
            let sets: Vec<u8> = rules.line(l).into_iter().map(set).collect();
            narrow(&sets, rules.colors, rules.quota(l))[0] != 0
        });
        if fits && fill(rules, board, cell + 1, tries, rng) {
            return true;
        }
    }
    board[cell] = EMPTY;
    false
}

/// The colors to try in a square, in a random order that favors the ones its row
/// and column need most, like tiles drawn from a bag. With even odds, the last
/// rows often have no way to finish.
fn draw(rules: &Rules, board: &[u8], cell: usize, rng: &mut Rng) -> Vec<u8> {
    let left = |l: usize, color: u8| rules.quota(l) - rules.line(l).into_iter().filter(|&c| board[c] == color).count();
    let needs = |color| rules.through(cell).into_iter().map(|l| left(l, color)).product();
    let mut bag: Vec<(u8, usize)> = (1..=rules.colors as u8).map(|color| (color, needs(color))).filter(|t| t.1 > 0).collect();
    let mut out = Vec::new();
    while !bag.is_empty() {
        let mut at = rng.below(bag.iter().map(|t| t.1).sum());
        let pick = bag.iter().position(|t| at < t.1 || { at -= t.1; false });
        out.push(bag.swap_remove(pick.unwrap_or(0)).0);
    }
    out
}
