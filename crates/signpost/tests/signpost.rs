use dally_rng::Rng;
use dally_signpost::solver::solve;
use dally_signpost::{generate, Conflict, Game, Position, Puzzle, Reason, Refusal, NONE};

/// Brute-force count of paths, up to 2. Deliberately independent of the solver.
fn count_solutions(p: &Puzzle) -> usize {
    fn walk(p: &Puzzle, at: &[Option<usize>], cell: usize, k: usize, seen: &mut Vec<bool>) -> usize {
        let n = p.grid.len();
        if k == n {
            return 1;
        }
        let mut found = 0;
        for to in p.grid.ahead(cell) {
            // A printed number has to come up exactly when it's due.
            let due = at[k + 1].map_or(p.givens[to] == 0, |c| c == to);
            if seen[to] || !due {
                continue;
            }
            seen[to] = true;
            found += walk(p, at, to, k + 1, seen);
            seen[to] = false;
            if found > 1 {
                break;
            }
        }
        found
    }
    let n = p.grid.len();
    let at: Vec<_> = (0..=n).map(|k| p.givens.iter().position(|&g| k > 0 && g as usize == k)).collect();
    let first = at[1].unwrap();
    let mut seen = vec![false; n];
    seen[first] = true;
    walk(p, &at, first, 1, &mut seen)
}

#[test]
fn puzzles_have_one_solution_and_logic_finds_it() {
    for (size, count) in [(4, 200), (5, 100), (6, 40), (7, 20)] {
        for seed in 0..count {
            let p = generate(size, size, seed % 2 == 0, &mut Rng::new(seed));
            let n = size * size;
            if seed % 2 == 0 {
                assert_eq!((p.givens[0], p.givens[n - 1] as usize), (1, n));
            }
            let mut next = vec![NONE; n];
            assert_eq!(solve(&p.grid, &p.givens, &mut next), Ok(true), "{size} seed {seed}");
            assert_eq!(Position::new(&p.grid, &p.givens, &next).unwrap().numbers, p.solution);
            // Walking every path takes too long on the bigger boards.
            if size <= 5 {
                assert_eq!(count_solutions(&p), 1, "{size} seed {seed}");
            }
        }
    }
}

/// Every deduction has to agree with the one true solution, from wherever the
/// player has got to.
#[test]
fn hints_are_sound_and_finish_the_puzzle() {
    let mut seen = [0; 3];
    let mut counted = 0;
    for seed in 0..60 {
        let mut game = Game::new(4 + seed as usize % 4, seed % 3 != 0, seed);
        let solution = game.puzzle().solution.clone();
        // Start from some of the right links, made in no particular order.
        let mut rng = Rng::new(seed);
        for _ in 0..rng.below(12) {
            let c = rng.below(solution.len());
            if let Some(to) = solution.iter().position(|&k| k == solution[c] + 1) {
                let _ = game.link(c, to);
            }
        }
        while !game.solved() {
            let step = game.hint().expect("there's always a next step");
            assert_eq!(solution[step.from] + 1, solution[step.to]);
            seen[step.reason as usize] += 1;
            counted += usize::from(!step.crowded.is_empty());
            assert_eq!(game.link(step.from, step.to), Ok(()));
        }
        assert!(game.hint().is_none() && game.mistakes().is_empty() && game.clashes().is_empty());
        assert_eq!(game.position().numbers, solution);
    }
    assert!(seen[Reason::OneWayOut as usize] > 0 && seen[Reason::OneWayIn as usize] > 0 && counted > 0);
}

/// Play at random, right or wrong. Whatever happens, the board stays legal,
/// undo and redo retrace it, and a save brings it all back.
#[test]
fn random_play_holds_together() {
    let mut refused = 0;
    for seed in 0..60 {
        let mut game = Game::new(4 + seed as usize % 4, seed % 2 == 0, seed);
        let n = game.puzzle().grid.len();
        let mut rng = Rng::new(seed + 1000);
        let mut history = vec![(game.next().to_vec(), game.letters().to_vec())];
        for _ in 0..150 {
            let c = rng.below(n);
            let targets = game.position().targets(c);
            let changed = if rng.below(6) == 0 || targets.is_empty() {
                game.cut(c)
            } else {
                match game.link(c, targets[rng.below(targets.len())]) {
                    Ok(()) => true,
                    Err(why) => {
                        assert_eq!(why, Refusal::NoRoom);
                        refused += 1;
                        false
                    }
                }
            };
            if changed {
                history.push((game.next().to_vec(), game.letters().to_vec()));
            }
            let p = game.position();
            for chain in &p.chains {
                let letter = game.letters()[chain[0]];
                assert!(chain.iter().all(|&c| game.letters()[c] == letter));
                assert_eq!(letter != 0, chain.len() > 1 && p.numbers[chain[0]] == 0);
                assert!(letter == 0 || game.letters().iter().filter(|&&l| l == letter).count() == chain.len());
            }
        }
        for back in history.iter().rev().skip(1) {
            assert!(!game.undo().is_empty());
            assert_eq!((game.next(), game.letters()), (&back.0[..], &back.1[..]));
        }
        assert!(!game.can_undo());
        let half = history.len() / 2;
        for forward in &history[1..=half] {
            game.redo();
            assert_eq!(game.next(), forward.0);
        }
        let mut loaded = Game::load(&game.save()).expect("a save loads");
        assert_eq!(loaded.save(), game.save());
        for forward in &history[half + 1..] {
            loaded.redo();
            assert_eq!((loaded.next(), loaded.letters()), (&forward.0[..], &forward.1[..]));
        }
        assert!(!loaded.can_redo());
    }
    assert!(refused > 0);
}

#[test]
fn damaged_saves_never_panic() {
    let mut game = Game::new(5, true, 3);
    for _ in 0..8 {
        let step = game.hint().unwrap();
        game.link(step.from, step.to).unwrap();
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
            g.undo();
            g.redo();
            g.redo();
        }
    }
}

#[test]
fn mistakes_are_found_and_cleared() {
    for seed in 0..20 {
        let mut game = Game::new(5, true, seed);
        let s = game.puzzle().solution.clone();
        let p = game.position();
        let wrong = (0..25)
            .flat_map(|c| p.targets(c).into_iter().map(move |t| (c, t)))
            .find(|&(c, t)| s[t] != s[c] + 1 && p.fits(c, t));
        let Some((from, to)) = wrong else { continue };
        game.link(from, to).unwrap();
        assert!(game.mistakes().contains(&from) && game.hint().is_none());
        assert!(game.cut_mistakes());
        assert!(game.mistakes().is_empty() && game.hint().is_some());
    }
}

/// Cutting a link leaves it cut, even between consecutive numbers.
#[test]
fn cut_takes_the_way_out_first() {
    let mut game = Game::new(5, true, 1);
    while game.position().chains.len() > 8 {
        let step = game.hint().unwrap();
        game.link(step.from, step.to).unwrap();
    }
    let g = game.puzzle().givens.clone();
    let c = (0..25)
        .find(|&c| {
            let to = game.next()[c];
            to != NONE && game.position().prev[c] != NONE && g[c] == 0
        })
        .unwrap();
    let before = game.position().prev[c];
    assert!(game.cut(c));
    assert_eq!((game.next()[c], game.position().prev[c]), (NONE, before));
    assert!(game.cut(c));
    assert_eq!(game.position().prev[c], NONE);
    assert!(!game.cut(c));
}

/// A preview says what linking then does, and changes nothing itself.
#[test]
fn previews_match_what_linking_does() {
    let mut seen = [0; 3];
    let mut longest = 0;
    for seed in 0..60 {
        let mut game = Game::new(4 + seed as usize % 4, seed % 2 == 0, seed);
        let n = game.puzzle().grid.len();
        let mut rng = Rng::new(seed);
        for _ in 0..80 {
            let from = rng.below(n);
            let targets = game.position().targets(from);
            if targets.is_empty() {
                assert!(game.preview(from, rng.below(n)).is_none());
                game.cut(from);
                continue;
            }
            let to = targets[rng.below(targets.len())];
            let (saved, clashes, labels) = (game.save(), game.clashes(), game.labels());
            let (chains, chain) = (game.position().chains, game.position().chain);
            let p = game.preview(from, to).unwrap();
            assert_eq!(game.save(), saved);
            seen[p.conflict as usize] += 1;
            assert_eq!(p.conflict != Conflict::None, p.changes.iter().any(|c| c.bad));
            if p.conflict == Conflict::NoRoom {
                assert_eq!(game.link(from, to), Err(Refusal::NoRoom));
                // Every square of the chain without numbers counts on from the other.
                let (a, b) = (labels[from].number as usize, labels[to].number as usize);
                let cells = &chains[chain[if a != 0 { to } else { from }]];
                assert_eq!(p.changes.iter().map(|c| c.cell).collect::<Vec<_>>(), *cells);
                for (k, c) in p.changes.iter().enumerate() {
                    let number = if a != 0 { a + 1 + k } else { (b + k).saturating_sub(cells.len()) };
                    assert_eq!(c.label.number as usize, number);
                    longest = longest.max(k + 1);
                }
                continue;
            }
            game.link(from, to).unwrap();
            for (c, &label) in game.labels().iter().enumerate() {
                match p.changes.iter().find(|x| x.cell == c) {
                    Some(change) => assert_eq!(change.label, label),
                    None => assert_eq!(labels[c], label),
                }
            }
            assert_eq!(p.conflict == Conflict::Clash, game.clashes().iter().any(|c| !clashes.contains(c)));
        }
    }
    assert!(longest > 2);
    assert!(seen.iter().all(|&k| k > 0), "{seen:?}");
}
