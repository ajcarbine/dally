use dally_rng::Rng;
use dally_whittle::{generate, Game, Grid, Level, Op, Puzzle, Reason, Solver, KEEP, LEVELS, OPEN, OPS, OUT};
use std::collections::HashMap;

/// Every choice of operation and highest number.
const KINDS: [(Op, usize); 4] = [(Op::Add, 9), (Op::Add, 19), (Op::Multiply, 9), (Op::Multiply, 12)];

fn plain(op: Op, a: u16, b: u16) -> u16 {
    if op == Op::Add { a + b } else { a * b }
}

/// Every way to make the totals of these rows, as what it leaves each column
/// making. Unused columns stay as they start.
fn columns(g: &Grid, rows: std::ops::Range<usize>) -> Vec<[u16; 8]> {
    let n = g.size;
    let start = [if g.op == Op::Add { 0 } else { 1 }; 8];
    let fits = |made: &[u16; 8]| {
        (0..n).all(|x| {
            let total = g.totals[n + x] as u16;
            if g.op == Op::Add { made[x] <= total } else { total % made[x] == 0 }
        })
    };
    rows.fold(vec![start], |made, y| {
        let ways = (0..1u32 << n).filter_map(|set| {
            let mut way = start;
            (0..n).filter(|x| set >> x & 1 == 1).for_each(|x| way[x] = g.numbers[y * n + x] as u16);
            let total = way.iter().fold(start[0] as u32, |t, &v| if g.op == Op::Add { t + v as u32 } else { t * v as u32 });
            (total == g.totals[y]).then_some(way)
        });
        let ways: Vec<[u16; 8]> = ways.collect();
        let join = |m: &[u16; 8], w: &[u16; 8]| std::array::from_fn(|x| plain(g.op, m[x], w[x]));
        made.iter().flat_map(|m| ways.iter().map(move |w| join(m, w))).filter(fits).collect()
    })
}

/// Counts every solution: all the ways to fill the top half, matched with the
/// ways to fill the bottom half that make up the rest of each column.
/// Deliberately independent of the solver and of `Grid`'s own arithmetic.
fn count_solutions(g: &Grid) -> usize {
    let n = g.size;
    let mut top: HashMap<[u16; 8], usize> = HashMap::new();
    for made in columns(g, 0..n / 2) {
        *top.entry(made).or_default() += 1;
    }
    let rest = |made: &[u16; 8]| {
        let mut rest = *made;
        for x in 0..n {
            let total = g.totals[n + x] as u16;
            rest[x] = if g.op == Op::Add { total - made[x] } else { total / made[x] };
        }
        rest
    };
    columns(g, n / 2..n).iter().filter_map(|made| top.get(&rest(made))).sum()
}

#[test]
fn puzzles_have_one_solution_and_logic_finds_it() {
    for size in 5..=8 {
        for (op, top) in KINDS {
            for seed in 0..60 {
                let level = LEVELS[seed as usize % 3];
                let Puzzle { grid, solution, level: made, .. } = generate(op, size, top, level, &mut Rng::new(seed));
                let name = format!("{op:?} {size}x{size}, up to {top}, seed {seed}");
                assert_eq!(made, level, "{name}");
                assert!(grid.numbers.iter().all(|&n| (op.lowest()..=top).contains(&(n as usize))));
                for l in 0..size * 2 {
                    let kept = grid.line(l).filter(|&c| solution[c] == KEEP);
                    assert_eq!(kept.clone().map(|c| grid.numbers[c] as u16).reduce(|a, b| plain(op, a, b)), Some(grid.totals[l] as u16), "{name}");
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
        for op in OPS {
            let grid = Grid::new(op, size, vec![5; size * size], &solution);
            assert_eq!(count_solutions(&grid), arrangements);
            assert!(Solver::new(&grid).level().is_none());
        }
    }
}

/// Every hint has to agree with the one true solution, from wherever the player
/// has got to, and lead to the end.
#[test]
fn hints_are_sound_and_finish_the_puzzle() {
    let mut seen = [[0; 4]; 2];
    for size in 5..=8 {
        for (op, top) in KINDS {
            for seed in 0..24 {
                let mut game = Game::new(op, size, top, LEVELS[seed as usize % 3], seed).unwrap();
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
                    seen[op as usize][step.reason as usize] += 1;
                    assert!(game.mark(&step.cells, step.mark));
                }
                assert!(game.hint().is_none() && game.mistakes().is_empty() && game.clashes().is_empty());
                assert_eq!(game.current(), game.grid().totals);
            }
        }
    }
    assert!(seen.iter().flatten().all(|&n| n > 0), "{seen:?}");
}

/// What a hint says is true of its line alone: marking the square the other way
/// leaves no way to make the total.
#[test]
fn hints_follow_from_their_line() {
    for seed in 0..60 {
        let (op, top) = KINDS[seed as usize % 4];
        let mut game = Game::new(op, 7, top, LEVELS[seed as usize % 3], seed).unwrap();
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
                    let kept = line.iter().enumerate().filter(|(i, _)| stays(*i)).map(|(_, &c)| grid.numbers[c] as u32);
                    let made: u32 = if op == Op::Add { kept.sum() } else { kept.product() };
                    fits && made == grid.totals[step.line]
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
    let mut game = Game::new(Op::Add, 6, 9, Level::Easy, 1).unwrap();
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
    for (size, op) in (5..=8).flat_map(|size| OPS.map(|op| (size, op))) {
        let top = KINDS[op as usize * 2 + size % 2].1;
        let mut game = Game::new(op, size, top, LEVELS[size % 3], size as u64).unwrap();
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
    for op in OPS {
        let mut game = Game::new(op, 5, 9, Level::Medium, 3).unwrap();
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
                g.current();
                g.undo();
                g.redo();
                g.redo();
            }
        }
    }
}

/// Saves from before multiplying said nothing about the operation.
#[test]
fn older_saves_load_as_adding() {
    let mut game = Game::new(Op::Add, 6, 19, Level::Medium, 7).unwrap();
    let step = game.hint().unwrap();
    game.mark(&step.cells, step.mark);
    let mut old = game.save();
    old[0] = 1;
    old.remove(1);
    let loaded = Game::load(&old).expect("an older save loads");
    assert_eq!(loaded.puzzle(), game.puzzle());
    assert_eq!(loaded.save(), game.save());
}

#[test]
fn mistakes_are_found_and_cleared() {
    let mut game = Game::new(Op::Add, 6, 19, Level::Medium, 5).unwrap();
    let s = game.puzzle().solution.clone();
    game.mark(&[0], s[0]);
    game.mark(&[1], OUT + KEEP - s[1]);
    assert_eq!(game.mistakes(), [1]);
    assert!(game.hint().is_none());
    assert!(game.clear_mistakes());
    assert!(game.mistakes().is_empty() && game.hint().is_some());
    assert_eq!(game.marks()[..2], [s[0], OPEN]);
}

/// A total is marked only once too much of its line is crossed out. What's kept
/// is the player's own note, so it's never marked, even when it's wrong.
#[test]
fn totals_out_of_reach_are_marked() {
    let mut game = Game::new(Op::Add, 5, 9, Level::Easy, 2).unwrap();
    assert!(game.clashes().is_empty());
    let row: Vec<usize> = (0..5).collect();
    let solution = game.puzzle().solution.clone();
    let stays: Vec<usize> = row.iter().copied().filter(|&c| solution[c] == KEEP).collect();
    game.mark(&stays[..1], OUT);
    let short = game.current()[0] < game.grid().totals[0];
    assert_eq!(game.clashes().contains(&0), short);
    game.mark(&row, OUT);
    assert!(game.clashes().contains(&0) && game.current()[0] == 0);
    // Keeping everything goes over, since every line has something to cross out.
    game.mark(&row, KEEP);
    assert!(!game.mistakes().is_empty() && game.clashes().is_empty());
}

/// When multiplying, a wrong number kept or a needed factor crossed out isn't
/// marked while what's left is still over the total.
#[test]
fn wrong_factors_are_not_marked() {
    let mut missing = 0;
    for seed in 0..20 {
        let mut game = Game::new(Op::Multiply, 5, 9, Level::Easy, seed).unwrap();
        for c in 0..25 {
            let wrong = OUT + KEEP - game.puzzle().solution[c];
            game.mark(&[c], wrong);
            assert_eq!(game.mistakes(), [c]);
            let under: Vec<usize> = (0..10).filter(|&l| game.current()[l] < game.grid().totals[l]).collect();
            assert_eq!(game.clashes(), under);
            assert!(wrong == OUT || under.is_empty());
            let broken = (0..10).any(|l| game.grid().split(game.marks(), l).is_none());
            missing += (wrong == OUT && broken && under.is_empty()) as usize;
            game.undo();
        }
    }
    assert!(missing > 0);
}

/// When multiplying, a kept number that doesn't divide its total breaks the line,
/// however small it is, and so does crossing out a factor the total needs.
#[test]
fn factors_that_cannot_work_break_the_line() {
    let row = [2, 3, 5, 7, 8];
    let numbers = row.repeat(5);
    let solution: Vec<u8> = (0..25).map(|c| if c % 5 < 3 { KEEP } else { OUT }).collect();
    let grid = Grid::new(Op::Multiply, 5, numbers, &solution);
    assert_eq!(grid.totals[0], 30);
    let mut marks = vec![OPEN; 25];
    assert_eq!(grid.split(&marks, 0), Some((30, 56)));
    marks[3] = KEEP; // 7
    assert_eq!(grid.split(&marks, 0), None);
    marks[3] = OPEN;
    marks[2] = OUT; // 5
    assert_eq!(grid.split(&marks, 0), None);
}

/// Tapping through the marks is one move, and leaves the moves before it alone.
#[test]
fn remarking_is_one_move() {
    let mut game = Game::new(Op::Add, 8, 9, Level::Hard, 4).unwrap();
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
    let refused = |op, size, top| Game::new(op, size, top, Level::Easy, 1).is_none();
    for op in OPS {
        assert!(refused(op, 4, 9) && refused(op, 9, 9) && refused(op, 5, 8));
    }
    assert!(refused(Op::Add, 5, 20) && refused(Op::Multiply, 5, 13));
}
