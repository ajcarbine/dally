use dally_rng::Rng;
use dally_unruly::solver::LEVELS;
use dally_unruly::{generate, Game, Level, Puzzle, Reason, Rules, Solver, EMPTY};

const TWO: [(usize, usize); 4] = [(8, 8), (10, 10), (10, 14), (14, 10)];
const THREE: [(usize, usize); 4] = [(9, 9), (9, 12), (12, 9), (12, 12)];

fn kind(sizes: [(usize, usize); 4], colors: usize, unique: bool) -> Vec<Rules> {
    sizes.into_iter().map(|(w, h)| Rules::new(w, h, colors, unique).unwrap()).collect()
}
/// Every size the game offers, both ways up. The extra rule is only offered
/// with two colors.
fn shapes() -> Vec<Rules> {
    [kind(TWO, 2, false), kind(TWO, 2, true), kind(THREE, 3, false)].concat()
}

/// Brute-force count of solutions, up to 2. Deliberately independent of the
/// solver and of `Rules`, apart from the sizes.
fn count_solutions(p: &Puzzle) -> usize {
    fn go(p: &Puzzle, b: &mut Vec<u8>, at: usize) -> usize {
        let Rules { w, h, colors, unique } = p.rules;
        if at == b.len() {
            let rows: Vec<Vec<u8>> = (0..h).map(|y| b[y * w..(y + 1) * w].to_vec()).collect();
            let columns: Vec<Vec<u8>> = (0..w).map(|x| (0..h).map(|y| b[y * w + x]).collect()).collect();
            let same = |v: &Vec<Vec<u8>>| (0..v.len()).any(|i| v[..i].contains(&v[i]));
            return usize::from(!unique || !(same(&rows) || same(&columns)));
        }
        if p.givens[at] != 0 {
            return go(p, b, at + 1);
        }
        let (x, y) = ((at % w) as isize, (at / w) as isize);
        let mut found = 0;
        for color in 1..=colors as u8 {
            b[at] = color;
            let is = |dx: isize, dy: isize| {
                let (x, y) = (x + dx, y + dy);
                (0..w as isize).contains(&x) && (0..h as isize).contains(&y) && b[y as usize * w + x as usize] == color
            };
            let across = (0..w as isize).filter(|&i| is(i - x, 0)).count();
            let down = (0..h as isize).filter(|&i| is(0, i - y)).count();
            // Every way for this square to be one of three in a line, or around a corner.
            let line = |x, y| is(x, y) && (is(2 * x, 2 * y) || is(-x, -y));
            let corner = |x, y| [is(x, 0), is(0, y), is(x, y)].into_iter().filter(|&b| b).count() > 1;
            let three = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(x, y)| line(x, y))
                || colors == 3 && [(1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().any(|(x, y)| corner(x, y));
            if across <= w / colors && down <= h / colors && !three {
                found += go(p, b, at + 1);
            }
            b[at] = 0;
            if found > 1 {
                break;
            }
        }
        found
    }
    go(p, &mut p.givens.clone(), 0)
}

fn one_solution(shapes: Vec<Rules>) {
    for rules in shapes {
        for seed in 0..36 {
            let level = LEVELS[seed as usize % 3];
            let p = generate(&rules, level, &mut Rng::new(seed));
            assert_eq!(p.level, level);
            assert!(rules.follows(&p.solution) && !p.solution.contains(&EMPTY));
            let mut board = p.givens.clone();
            let solver = Solver::new(&rules);
            assert!(solver.solve(&mut board, level), "{rules:?} seed {seed}");
            assert_eq!(board, p.solution, "{rules:?} seed {seed}");
            // No easier level gets there.
            for &easier in LEVELS.iter().filter(|&&l| l < level) {
                assert!(!solver.solve(&mut p.givens.clone(), easier), "{rules:?} seed {seed}");
            }
            // Trying every coloring takes too long on the biggest boards.
            if rules.len() <= 81 {
                assert_eq!(count_solutions(&p), 1, "{rules:?} seed {seed}");
            }
        }
    }
}

#[test]
fn puzzles_have_one_solution_and_logic_finds_it() {
    one_solution(kind(TWO, 2, false));
}
#[test]
fn so_do_puzzles_without_matching_lines() {
    one_solution(kind(TWO, 2, true));
}
#[test]
fn so_do_puzzles_with_three_colors() {
    one_solution(kind(THREE, 3, false));
}

/// Every hint has to agree with the one true solution, from wherever the
/// player has got to, and say what it follows from. Returns how often each
/// reason came up.
fn follow_hints(shapes: Vec<Rules>) -> [usize; 6] {
    let mut seen = [0; 6];
    for rules in shapes {
        for seed in 0..12 {
            let mut game = Game::new(rules, LEVELS[seed as usize % 3], seed);
            let solution = game.puzzle().solution.clone();
            let mut rng = Rng::new(seed);
            for _ in 0..rng.below(rules.len() / 2) {
                let c = rng.below(rules.len());
                game.fill(&[c], solution[c]);
            }
            while !game.solved() {
                let hint = game.hint().expect("there's always a next step");
                let step = hint.step;
                assert_eq!(solution[step.cell], step.color);
                assert_eq!(game.board()[step.cell], EMPTY);
                assert!(hint.support.iter().all(|&c| game.board()[c] != EMPTY));
                assert!(!hint.support.is_empty(), "{step:?}");
                seen[step.reason as usize] += 1;
                assert!(game.fill(&[step.cell], step.color));
            }
            assert!(game.hint().is_none() && game.mistakes().is_empty() && game.clashes().is_empty());
        }
    }
    seen
}

#[test]
fn hints_are_sound_and_finish_the_puzzle() {
    let [neighbors, full, needed, twin, line, far] = follow_hints(kind(TWO, 2, true));
    // With two colors, a square that can't be one of them is the other, so
    // counting where a color can still go never comes up.
    assert!(neighbors > 0 && full > 0 && needed == 0 && twin > 0 && line > 0 && far > 0);
}
#[test]
fn hints_work_with_three_colors() {
    let [neighbors, full, needed, twin, line, far] = follow_hints(kind(THREE, 3, false));
    assert!(neighbors > 0 && full > 0 && needed > 0 && twin == 0 && line > 0 && far > 0);
}

/// The squares a hint points at are enough: on a board with nothing else on it,
/// no other color works there.
#[test]
fn hints_point_at_all_the_reasons() {
    for rules in shapes() {
        for seed in 0..6 {
            let mut game = Game::new(rules, LEVELS[seed as usize % 3], seed);
            while let Some(hint) = game.hint() {
                let step = hint.step;
                if matches!(step.reason, Reason::Neighbors | Reason::Full) {
                    let mut bare = vec![EMPTY; rules.len()];
                    hint.support.iter().for_each(|&c| bare[c] = game.board()[c]);
                    for other in (1..=rules.colors as u8).filter(|&c| c != step.color) {
                        bare[step.cell] = other;
                        assert!(!rules.follows(&bare), "{step:?}");
                    }
                }
                game.fill(&[step.cell], step.color);
            }
            assert!(game.solved());
        }
    }
}

#[test]
fn random_play_holds_together() {
    for (k, rules) in shapes().into_iter().enumerate() {
        let mut game = Game::new(rules, LEVELS[k % 3], k as u64);
        let givens = game.puzzle().givens.clone();
        let mut rng = Rng::new(k as u64 + 100);
        let mut history = vec![game.board().to_vec()];
        for _ in 0..200 {
            let cells: Vec<usize> = (0..1 + rng.below(4)).map(|_| rng.below(rules.len() + 3)).collect();
            if game.fill(&cells, rng.below(rules.colors + 2) as u8) {
                history.push(game.board().to_vec());
            }
            assert!(givens.iter().zip(game.board()).all(|(&g, &b)| g == EMPTY || g == b));
            assert_eq!(game.clashes().is_empty(), rules.follows(game.board()));
        }
        for back in history.iter().rev().skip(1) {
            assert!(!game.undo().is_empty());
            assert_eq!(game.board(), back);
        }
        assert!(!game.can_undo() && game.undo().is_empty());
        let half = history.len() / 2;
        (0..half).for_each(|_| drop(game.redo()));
        let mut loaded = Game::load(&game.save()).expect("a save loads");
        assert_eq!(loaded.save(), game.save());
        assert_eq!(loaded.puzzle(), game.puzzle());
        for forward in &history[half + 1..] {
            loaded.redo();
            assert_eq!(loaded.board(), forward);
        }
        assert!(!loaded.can_redo());
    }
}

#[test]
fn damaged_saves_never_panic() {
    for (side, colors) in [(6, 2), (9, 3)] {
        let mut game = Game::new(Rules::new(side, side, colors, true).unwrap(), Level::Medium, 3);
        for _ in 0..8 {
            let step = game.hint().unwrap().step;
            game.fill(&[step.cell], step.color);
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
                g.undo();
                g.redo();
                g.redo();
            }
        }
    }
}

#[test]
fn mistakes_are_found_and_cleared() {
    for rules in shapes() {
        let mut game = Game::new(rules, Level::Easy, 5);
        let (givens, s) = (game.puzzle().givens.clone(), game.puzzle().solution.clone());
        let open: Vec<usize> = (0..s.len()).filter(|&c| givens[c] == EMPTY).collect();
        game.fill(&open[..1], s[open[0]]);
        game.fill(&open[1..2], s[open[1]] % rules.colors as u8 + 1);
        assert_eq!(game.mistakes(), [open[1]]);
        assert!(game.hint().is_none());
        assert!(game.clear_mistakes());
        assert!(game.mistakes().is_empty() && game.hint().is_some());
        assert_eq!(game.board()[open[0]], s[open[0]]);
    }
}

/// Tapping through the colors is one move, and ends where it started if it
/// comes back around.
#[test]
fn refilling_is_one_move() {
    let mut game = Game::new(Rules::new(9, 9, 3, false).unwrap(), Level::Easy, 2);
    let c = game.board().iter().rposition(|&b| b == EMPTY).unwrap();
    let start = game.board().to_vec();
    game.fill(&[c], 1);
    game.refill(&[c], 2);
    game.refill(&[c], 3);
    assert_eq!(game.board()[c], 3);
    assert_eq!(game.undo(), [c]);
    assert_eq!(game.board(), start);
    game.redo();
    assert_eq!(game.board()[c], 3);
    assert!(!game.refill(&[c], EMPTY));
    assert_eq!(game.board(), start);
    assert!(!game.can_undo() && !game.can_redo());
}

/// Once a square is back where it started, its move is gone. Tapping on from
/// there must leave the moves before it alone.
#[test]
fn refilling_leaves_other_squares_alone() {
    for rules in shapes() {
        let mut game = Game::new(rules, Level::Easy, 4);
        let open: Vec<usize> = (0..rules.len()).filter(|&c| game.board()[c] == EMPTY).collect();
        // Moves on other squares first, one of them a drag over several.
        game.fill(&open[..1], 1);
        game.fill(&open[1..4], 2);
        let before = game.board().to_vec();
        let c = open[5];
        game.fill(&[c], 1);
        for tap in 2..30 {
            let color = (tap % (rules.colors + 1)) as u8;
            game.refill(&[c], color);
            let mut expected = before.clone();
            expected[c] = color;
            assert_eq!(game.board(), expected, "{rules:?} tap {tap}");
        }
        while game.board()[c] != EMPTY {
            game.undo();
        }
        assert_eq!(game.board(), before);
    }
}

#[test]
fn rules_are_told_apart() {
    let two = Rules::new(6, 6, 2, true).unwrap();
    let three = Rules::new(9, 9, 3, true).unwrap();
    let row = |r: &[u8]| [r, &[0; 30]].concat();
    let crowded = |rules: &Rules, squares: &[(usize, usize)]| {
        let mut board = vec![EMPTY; rules.len()];
        squares.iter().for_each(|(x, y)| board[y * rules.w + x] = 1);
        rules.crowded(&board).len()
    };
    for rules in [&two, &three] {
        // Two together is fine either way, and so is a gap or a diagonal.
        assert_eq!(crowded(rules, &[(0, 0), (1, 0), (3, 0), (4, 1), (5, 2), (5, 3)]), 0);
        // Three in a line never are.
        assert_eq!(crowded(rules, &[(3, 0), (4, 0), (5, 0), (0, 1)]), 3);
        assert_eq!(crowded(rules, &[(2, 3), (2, 4), (2, 5)]), 3);
    }
    // Around a corner, it depends on the colors.
    for corner in [[(1, 1), (2, 1), (1, 2)], [(1, 1), (2, 1), (2, 2)], [(1, 1), (1, 2), (2, 2)], [(2, 1), (1, 2), (2, 2)]] {
        assert_eq!((crowded(&two, &corner), crowded(&three, &corner)), (0, 3));
    }
    assert_eq!(two.extras(&row(&[1, 1, 0, 1, 0, 1])), [0, 1, 3, 5]);
    let twin = [vec![1, 1, 2, 2, 1, 2], vec![0; 6], vec![1, 1, 2, 2, 1, 2], vec![0; 18]].concat();
    assert_eq!(two.twins(&twin), [(0, 2)]);
    assert!(Rules { unique: false, ..two }.twins(&twin).is_empty());
    assert!(Rules::new(8, 8, 3, false).is_none() && Rules::new(9, 9, 2, false).is_none());
    assert!(Rules::new(6, 6, 3, false).is_none());
    assert!(Rules::new(6, 6, 1, false).is_none() && Rules::new(6, 6, 0, false).is_none());
}
