use dally_rng::Rng;
use dally_sudoku::board::{bit, candidates, digits, Values, HOUSES};
use dally_sudoku::generator::generate;
use dally_sudoku::solver::Solver;
use dally_sudoku::{Game, Level, Technique};

const LEVELS: [Level; 4] = [Level::Easy, Level::Medium, Level::Hard, Level::Expert];

/// Brute-force solution count, up to 2. Deliberately independent of `Solver`.
fn count_solutions(values: &mut Values) -> usize {
    let marks = candidates(values);
    let Some(c) = (0..81).filter(|&c| values[c] == 0).min_by_key(|&c| marks[c].count_ones()) else { return 1 };
    let mut n = 0;
    for d in digits(marks[c]) {
        values[c] = d;
        n += count_solutions(values);
        if n > 1 {
            break;
        }
    }
    values[c] = 0;
    n
}

fn parse(s: &str) -> Values {
    let v: Vec<u8> = s.bytes().map(|b| if b == b'.' { 0 } else { b - b'0' }).collect();
    v.try_into().unwrap()
}

#[test]
fn puzzles_are_unique_symmetric_and_graded() {
    for level in LEVELS {
        for seed in 0..15 {
            let p = generate(level, &mut Rng::new(seed));
            for house in HOUSES {
                assert_eq!(house.iter().fold(0, |s, &c| s | bit(p.solution[c])), 0x1ff);
            }
            assert!((0..81).all(|c| p.givens[c] == 0 || p.givens[c] == p.solution[c]));
            assert!((0..81).all(|c| (p.givens[c] == 0) == (p.givens[80 - c] == 0)));
            assert_eq!(count_solutions(&mut p.givens.clone()), 1, "{level:?} seed {seed}");

            let mut s = Solver::new(&p.givens);
            assert!(s.run(level.hardest()));
            assert_eq!(s.values, p.solution);
            if let Some(t) = level.too_easy() {
                assert!(!Solver::new(&p.givens).run(t), "{level:?} seed {seed} is too easy");
            }
        }
    }
}

/// At every point in a solve, whatever any technique deduces must agree with
/// the one true solution.
#[test]
fn every_technique_is_sound() {
    let mut seen = [0; 11];
    for level in [Level::Hard, Level::Expert] {
        for seed in 100..160 {
            let p = generate(level, &mut Rng::new(seed));
            let mut s = Solver::new(&p.givens);
            while !s.solved() {
                for step in Technique::ALL.into_iter().filter_map(|t| s.find(t)) {
                    seen[step.technique as usize] += 1;
                    assert!(step.place != 0 || !step.eliminate.is_empty());
                    if step.place != 0 {
                        assert_eq!(p.solution[step.cells[0]], step.place, "{step:?}");
                    }
                    for &(c, set) in &step.eliminate {
                        assert_eq!(set & bit(p.solution[c]), 0, "{step:?}");
                        assert_eq!(set & !s.marks[c], 0, "{step:?}");
                    }
                }
                let step = s.next_step(Technique::XyzWing).expect("generated puzzles can be solved");
                s.apply(&step);
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "techniques never exercised: {seen:?}");
}

#[test]
fn known_puzzle() {
    let givens = parse("53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79");
    let solution = parse("534678912672195348198342567859761423426853791713924856961537284287419635345286179");
    let mut s = Solver::new(&givens);
    assert!(s.run(Technique::NakedSingle));
    assert_eq!(s.values, solution);
}

#[test]
fn hints_finish_a_game_from_any_point() {
    for level in LEVELS {
        for seed in 0..12 {
            let mut rng = Rng::new(seed);
            let mut g = Game::new(level, seed);
            // Start from a variety of places: no notes, full notes, or sparse
            // notes, with some squares already filled.
            if seed % 3 == 1 {
                g.fill_notes();
            }
            for _ in 0..rng.below(15) {
                let c = rng.below(81);
                if g.values()[c] == 0 {
                    if seed % 3 == 2 {
                        g.toggle_note(&[c], 1 + rng.below(9) as u8);
                    } else {
                        g.place(c, g.solution()[c], true);
                    }
                }
            }
            for step in 0.. {
                if g.solved() {
                    break;
                }
                assert!(step < 600, "{level:?} seed {seed}: hints go round in circles");
                assert!(g.apply_hint(seed % 2 == 0), "{level:?} seed {seed}: no hint");
                assert!(g.mistakes().is_empty());
            }
            assert!(g.hint().is_none());
        }
    }
}

fn blanks(g: &Game) -> Vec<usize> {
    (0..81).filter(|&c| g.givens()[c] == 0).collect()
}

#[test]
fn givens_cannot_be_changed() {
    let mut g = Game::new(Level::Easy, 1);
    let given = (0..81).find(|&c| g.givens()[c] != 0).unwrap();
    assert!(!g.place(given, 1, true) && !g.erase(&[given]) && !g.toggle_note(&[given], 1));
    assert!(!g.can_undo());
}

#[test]
fn placing_tidies_notes_and_undo_restores_them() {
    let mut g = Game::new(Level::Hard, 2);
    g.fill_notes();
    let full = g.notes();
    let c = blanks(&g)[0];
    let d = g.solution()[c];
    assert!(g.place(c, d, true));
    let tidied = (0..81).filter(|&p| g.notes()[p] != full[p] && p != c).count();
    assert!(tidied > 0);
    assert!((0..81).all(|p| !dally_sudoku::board::sees(c, p) || g.notes()[p] & bit(d) == 0));
    assert_eq!(g.undo().len(), tidied + 1, "one undo takes back the digit and the tidying");
    assert_eq!(g.notes(), full);
    assert_eq!(g.values()[c], 0);
    assert!(!g.redo().is_empty());
    assert_eq!(g.values()[c], d);

    // Without tidying, other notes are left alone, and erasing brings back the square's own.
    g.undo();
    g.place(c, d, false);
    assert!(!g.can_redo());
    assert!((0..81).all(|p| p == c || g.notes()[p] == full[p]));
    g.erase(&[c]);
    assert_eq!(g.notes(), full);
    g.erase(&[c]);
    assert_eq!(g.notes()[c], 0);
}

#[test]
fn notes_toggle_across_a_selection() {
    let mut g = Game::new(Level::Medium, 3);
    let b = blanks(&g);
    g.toggle_note(&b[..1], 4);
    // Mixed selection: adds to the rest rather than flipping each one.
    g.toggle_note(&b[..3], 4);
    assert!(b[..3].iter().all(|&c| g.notes()[c] == bit(4)));
    g.toggle_note(&b[..3], 4);
    assert!(b[..3].iter().all(|&c| g.notes()[c] == 0));
}

#[test]
fn clashes_and_mistakes() {
    let mut g = Game::new(Level::Easy, 4);
    let c = blanks(&g)[0];
    let clash = (1..=9).find(|&d| candidates(&g.values())[c] & bit(d) == 0).unwrap();
    g.place(c, clash, true);
    assert!(g.clashes().contains(&c) && g.clashes().len() > 1);
    assert_eq!(g.mistakes(), vec![c]);
    assert!(g.hint().is_none());
    g.place(c, clash, true);
    assert_eq!(g.values()[c], 0, "the same digit again takes it out");
}

#[test]
fn restart_is_undoable() {
    let mut g = Game::new(Level::Easy, 5);
    let c = blanks(&g)[0];
    g.place(c, g.solution()[c], true);
    g.restart();
    assert_eq!(g.values(), *g.givens());
    g.undo();
    assert_ne!(g.values(), *g.givens());
}

#[test]
fn saves_round_trip_with_history() {
    let mut g = Game::new(Level::Expert, 6);
    g.fill_notes();
    let b = blanks(&g);
    g.place(b[0], g.solution()[b[0]], true);
    g.place(b[1], 5, true);
    g.undo();
    let save = g.save();
    let mut l = Game::load(&save).unwrap();
    assert_eq!(l.save(), save);
    assert_eq!((l.level(), l.can_undo(), l.can_redo()), (Level::Expert, true, true));
    l.undo();
    l.undo();
    assert!(!l.can_undo());
    assert_eq!(l.values(), *l.givens());

    // Damaged data is refused, never a panic.
    for n in 0..save.len() {
        assert!(Game::load(&save[..n]).is_none());
        let mut bad = save.clone();
        bad[n] = 0xff;
        let _ = Game::load(&bad);
    }
}

/// Run with `cargo test --release -- --ignored --nocapture timing`.
#[test]
#[ignore = "reports generation times"]
fn timing() {
    for level in LEVELS {
        let mut times: Vec<_> = (0..300)
            .map(|seed| {
                let t = std::time::Instant::now();
                let p = generate(level, &mut Rng::new(seed));
                (t.elapsed(), p.givens.iter().filter(|&&v| v != 0).count())
            })
            .collect();
        let givens = times.iter().map(|t| t.1);
        let (min, max) = (givens.clone().min().unwrap(), givens.max().unwrap());
        times.sort();
        println!("{level:?}: median {:?}, worst {:?}, givens {min}-{max}", times[150].0, times[299].0);
    }
}
