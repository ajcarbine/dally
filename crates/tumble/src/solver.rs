//! Plays boards through, to see how many points they're good for, and to find a way to a goal.

use crate::board::{Board, Setup, Swap};
use dally_rng::Rng;

/// The most promising of a few swaps picked at random, or of all of them. `None` if there aren't any.
fn choose(board: &Board, setup: &Setup, picks: Option<usize>, rng: &mut Rng) -> Option<(Swap, Board)> {
    let mut swaps: Vec<Swap> = board.swaps().collect();
    if let Some(picks) = picks.filter(|_| !swaps.is_empty()) {
        swaps = (0..picks).map(|_| swaps[rng.below(swaps.len())]).collect();
    }
    swaps.into_iter().filter_map(|swap| Some((swap, board.after(swap, setup)?))).max_by_key(|(_, after)| promise(after))
}

/// Points now, and what's there to make more with. Running out of swaps is the worst that can happen.
fn promise(board: &Board) -> u32 {
    board.points() + 60 * board.power_ups() as u32 + 15 * board.swaps().take(8).count() as u32
}

/// Play until no swaps are left, as someone might who looks at a few each time.
pub fn play(board: &Board, setup: &Setup, picks: usize, rng: &mut Rng) -> Board {
    let mut now = *board;
    while let Some((_, after)) = choose(&now, setup, Some(picks), rng) {
        now = after;
    }
    now
}

/// Swaps that reach `goal`, in order, or `None` if it can't find any by the time it has made about
/// `limit` of them. The same board always gives the same answer.
///
/// It starts with the best swap each time. If it runs out of them too soon, it goes back a little and
/// tries another way, and further back the more often that happens.
pub fn solve(board: &Board, setup: &Setup, goal: u32, limit: usize) -> Option<Vec<Swap>> {
    let mut rng = Rng::new(goal as u64);
    let mut played: Vec<(Board, Swap)> = Vec::new();
    let mut now = *board;
    let mut failed = 0;
    for _ in 0..limit {
        if now.points() >= goal {
            return Some(played.into_iter().map(|(_, swap)| swap).collect());
        }
        if let Some((swap, after)) = choose(&now, setup, (failed > 0).then_some(3), &mut rng) {
            played.push((now, swap));
            now = after;
            continue;
        }
        failed += 1;
        let back = (1 + rng.below(3 + failed)).min(played.len());
        (now, _) = played.drain(played.len() - back..).next()?; // or there was nothing to swap from the start
    }
    None
}
