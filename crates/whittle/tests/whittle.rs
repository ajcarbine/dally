use dally_rng::Rng;
use dally_whittle::{generate, Game, Grid, Level, Puzzle, Reason, Solver, KEEP, LEVELS, OPEN, OUT};
use std::collections::HashMap;

const TOPS: [usize; 2] = [9, 19];

/// Every way to make the totals of these rows, as the sums it leaves in the
/// columns. Each column gets a byte, since none can go past 8 × 19.
fn column_sums(g: &Grid, rows: std::ops::Range<usize>) -> Vec<u64> {
    let n = g.size;
    let fits = |sums: &u64| (0..n).all(|x| (sums >> (8 * x) & 255) as u32 <= g.totals[n + x]);
    rows.fold(vec![0], |sums, y| {
        let ways = (0..1u32 << n).filter_map(|set| {
            let kept = (0..n).filter(|x| set >> x & 1 == 1).map(|x| (x, g.numbers[y * n + x] as u64));
            let total: u64 = kept.clone().map(|(_, v)| v).sum();
            (total == g.totals[y] as u64).then(|| kept.map(|(x, v)| v << (8 * x)).sum::<u64>())
        });
        let ways: Vec<u64> = ways.collect();
        sums.iter().flat_map(|s| ways.iter().map(move |w| s + w)).filter(fits).collect()
    })
}

/// Counts every solution: all the ways to fill the top half, matched with the
/// ways to fill the bottom half that make up the rest of each column.
/// Deliberately independent of the solver and of `Grid`'s own sums.
fn count_solutions(g: &Grid) -> usize {
    let n = g.size;
    let goal: u64 = (0..n).map(|x| (g.totals[n + x] as u64) << (8 * x)).sum();
    let mut top: HashMap<u64, usize> = HashMap::new();
    for sums in column_sums(g, 0..n / 2) {
        *top.entry(sums).or_default() += 1;
    }
    column_sums(g, n / 2..n).iter().filter_map(|sums| top.get(&(goal - sums))).sum()
}

#[test]
fn puzzles_have_one_solution_and_logic_finds_it() {
    for size in 5..=8 {
        for top in TOPS {
            for seed in 0..60 {
                let level = LEVELS[seed as usize % 3];
                let Puzzle { grid, solution, level: made, .. } = generate(size, top, level, &mut Rng::new(seed));
                let name = format!("{size}x{size}, 1 to {top}, seed {seed}");
                assert_eq!(made, level, "{name}");
                assert!(grid.numbers.iter().all(|&n| (1..=top).contains(&(n as usize))));
                for l in 0..size * 2 {
                    let kept = grid.line(l).filter(|&c| solution[c] == KEEP);
                    assert_eq!(kept.clone().map(|c| grid.numbers[c] as u32).sum::<u32>(), grid.totals[l], "{name}");
                    assert!((1..size).contains(&kept.count()), "{name}");
                }
                let mut marks = vec![OPEN; size * size];
                assert!(Solver::new(&grid).solve(&mut marks, level), "{name}");
                assert_eq!(marks, solution, "{name}");
                // No easier level gets there.
                for &easier in LEVELS.iter().filter(|&&l| l < level) {
                    assert!(!Solver::new(&grid).solve(&mut vec![OPEN; size * size], easier), "{name}");
                }
                assert_eq!(count_solutions(&grid), 1, "{name}");
            }
        }
    }
}

/// The count has to be able to find more than one. With every number the same,
/// and one to keep in each line, any arrangement of them will do.
#[test]
fn counting_finds_every_solution() {
    for (size, arrangements) in [(2, 2), (3, 6), (4, 24), (5, 120)] {
        let solution: Vec<u8> = (0..size * size).map(|c| if c % size == c / size { KEEP } else { OUT }).collect();
        let grid = Grid::new(size, vec![5; size * size], &solution);
        assert_eq!(count_solutions(&grid), arrangements);
        assert!(Solver::new(&grid).level().is_none());
    }
}

/// Every hint has to agree with the one true solution, from wherever the player
/// has got to, and lead to the end.
#[test]
fn hints_are_sound_and_finish_the_puzzle() {
    let mut seen = [0; 4];
    for size in 5..=8 {
        for top in TOPS {
            for seed in 0..24 {
                let mut game = Game::new(size, top, LEVELS[seed as usize % 3], seed).unwrap();
                let solution = game.puzzle().solution.clone();
                let mut rng = Rng::new(seed);
                for _ in 0..rng.below(size * size / 2) {
                    let c = rng.below(size * size);
                    // Some players never mark what stays.
                    if seed % 2 == 0 || solution[c] == OUT {
                        game.mark(&[c], solution[c]);
                    }
                }
                while !game.solved() {
                    let step = game.hint().expect("there's always a next step");
                    assert!(!step.cells.is_empty());
                    assert!(step.cells.len() == 1 || step.reason == Reason::Done);
                    for &c in &step.cells {
                        assert_eq!(game.marks()[c], OPEN);
                        assert_eq!(solution[c], step.mark, "{step:?}");
                        assert!(game.grid().line(step.line).any(|x| x == c));
                    }
                    seen[step.reason as usize] += 1;
                    assert!(game.mark(&step.cells, step.mark));
                }
                assert!(game.hint().is_none() && game.mistakes().is_empty() && game.clashes().is_empty());
                assert_eq!(game.sums(), game.grid().totals);
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

/// What a hint says is true of its line alone: marking the square the other way
/// leaves no way to make the total.
#[test]
fn hints_follow_from_their_line() {
    for seed in 0..30 {
        let mut game = Game::new(7, TOPS[seed as usize % 2], LEVELS[seed as usize % 3], seed).unwrap();
        while let Some(step) = game.hint() {
            let grid = game.grid();
            for &cell in &step.cells {
                let line: Vec<usize> = grid.line(step.line).collect();
                let possible = (0..1u32 << line.len()).any(|set| {
                    let stays = |i: usize| set >> i & 1 == 1;
                    let fits = line.iter().enumerate().all(|(i, &c)| match game.marks()[c] {
                        _ if c == cell => stays(i) == (step.mark == OUT),
                        OPEN => true,
                        m => stays(i) == (m == KEEP),
                    });
                    let sum: u32 = line.iter().enumerate().filter(|(i, _)| stays(*i)).map(|(_, &c)| grid.numbers[c] as u32).sum();
                    fits && sum == grid.totals[step.line]
                });
                assert!(!possible, "{step:?}");
            }
            game.mark(&step.cells, step.mark);
        }
        assert!(game.solved());
    }
}

/// Crossing out the right numbers is enough. Marking the rest isn't needed.
#[test]
fn solved_without_marking_what_stays() {
    let mut game = Game::new(6, 9, Level::Easy, 1).unwrap();
    let out: Vec<usize> = (0..36).filter(|&c| game.puzzle().solution[c] == OUT).collect();
    game.mark(&out[1..], OUT);
    assert!(!game.solved());
    game.mark(&out[..1], OUT);
    assert!(game.solved() && !game.marks().contains(&KEEP));
    // It's over, so nothing changes until it's undone.
    assert!(!game.mark(&out, OPEN) && !game.remark(&out[..1], KEEP));
    assert_eq!(game.undo(), out[..1]);
    assert!(!game.solved());
}

#[test]
fn random_play_holds_together() {
    for size in 5..=8 {
        let mut game = Game::new(size, TOPS[size % 2], LEVELS[size % 3], size as u64).unwrap();
        let mut rng = Rng::new(size as u64 + 100);
        let mut history = vec![game.marks().to_vec()];
        for _ in 0..200 {
            let cells: Vec<usize> = (0..1 + rng.below(4)).map(|_| rng.below(size * size + 3)).collect();
            if game.mark(&cells, rng.below(4) as u8) {
                history.push(game.marks().to_vec());
            }
        }
        for back in history.iter().rev().skip(1) {
            assert!(!game.undo().is_empty());
            assert_eq!(game.marks(), back);
        }
        assert!(!game.can_undo() && game.undo().is_empty());
        let half = history.len() / 2;
        (0..half).for_each(|_| drop(game.redo()));
        let mut loaded = Game::load(&game.save()).expect("a save loads");
        assert_eq!(loaded.save(), game.save());
        assert_eq!(loaded.puzzle(), game.puzzle());
        for forward in &history[half + 1..] {
            loaded.redo();
            assert_eq!(loaded.marks(), forward);
        }
        assert!(!loaded.can_redo());
        assert!(loaded.restart() && loaded.marks().iter().all(|&m| m == OPEN));
        loaded.undo();
        assert_eq!(loaded.marks(), history.last().unwrap());
    }
}

#[test]
fn damaged_saves_never_panic() {
    let mut game = Game::new(5, 9, Level::Medium, 3).unwrap();
    for _ in 0..8 {
        let step = game.hint().unwrap();
        game.mark(&step.cells, step.mark);
    }
    game.undo();
    let data = game.save();
    for len in 0..data.len() {
        assert!(Game::load(&data[..len]).is_none());
    }
    let mut rng = Rng::new(9);
    for _ in 0..5000 {
        let mut bad = data.clone();
        bad[rng.below(data.len())] = rng.below(256) as u8;
        if let Some(mut g) = Game::load(&bad) {
            g.hint();
            g.clashes();
            g.sums();
            g.undo();
            g.redo();
            g.redo();
        }
    }
}

#[test]
fn mistakes_are_found_and_cleared() {
    let mut game = Game::new(6, 19, Level::Medium, 5).unwrap();
    let s = game.puzzle().solution.clone();
    game.mark(&[0], s[0]);
    game.mark(&[1], OUT + KEEP - s[1]);
    assert_eq!(game.mistakes(), [1]);
    assert!(game.hint().is_none());
    assert!(game.clear_mistakes());
    assert!(game.mistakes().is_empty() && game.hint().is_some());
    assert_eq!(game.marks()[..2], [s[0], OPEN]);
}

/// A total is marked only once its line can't make it, whatever comes next.
#[test]
fn impossible_totals_are_marked() {
    let mut game = Game::new(5, 9, Level::Easy, 2).unwrap();
    assert!(game.clashes().is_empty());
    let row: Vec<usize> = (0..5).collect();
    let solution = game.puzzle().solution.clone();
    let stays: Vec<usize> = row.iter().copied().filter(|&c| solution[c] == KEEP).collect();
    game.mark(&stays[..1], OUT);
    let short = game.sums()[0] < game.grid().totals[0];
    assert_eq!(game.clashes().contains(&0), short);
    game.mark(&row, OUT);
    assert!(game.clashes().contains(&0) && game.sums()[0] == 0);
    // Keeping everything goes over, since every line has something to cross out.
    game.mark(&row, KEEP);
    assert!(game.clashes().contains(&0));
    game.mark(&row, OPEN);
    assert!(game.clashes().is_empty());
}

/// Tapping through the marks is one move, and leaves the moves before it alone.
#[test]
fn remarking_is_one_move() {
    let mut game = Game::new(8, 9, Level::Hard, 4).unwrap();
    game.mark(&[1, 2, 3], OUT);
    let before = game.marks().to_vec();
    game.mark(&[5], OUT);
    game.remark(&[5], KEEP);
    assert_eq!(game.marks()[5], KEEP);
    assert_eq!(game.undo(), [5]);
    assert_eq!(game.marks(), before);
    game.redo();
    assert_eq!(game.marks()[5], KEEP);
    // Back where it started, its move is gone.
    assert!(!game.remark(&[5], OPEN));
    assert_eq!(game.marks(), before);
    game.remark(&[5], OUT);
    game.undo();
    assert_eq!(game.marks(), before);
    assert_eq!(game.undo(), [1, 2, 3]);
    assert!(!game.can_undo());
}

#[test]
fn sizes_out_of_range_are_refused() {
    assert!(Game::new(4, 9, Level::Easy, 1).is_none() && Game::new(9, 9, Level::Easy, 1).is_none());
    assert!(Game::new(5, 8, Level::Easy, 1).is_none() && Game::new(5, 20, Level::Easy, 1).is_none());
}
