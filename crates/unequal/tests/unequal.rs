use dally_rng::Rng;
use dally_unequal::rules::{beside, bit, numbers};
use dally_unequal::{
    generate, Game, Gap, Level, Mode, Puzzle, Rules, Sign, Solver, Technique, LEVELS, MODES, SIZES, TECHNIQUES,
};

/// Brute-force solution count, up to 2. Deliberately independent of `Solver`: it
/// tries every number left in some square, and only drops those that a filled
/// square or the squares across a sign or gap leave no room for.
fn count_solutions(rules: &Rules, sets: &[u16]) -> usize {
    let mut sets = sets.to_vec();
    loop {
        let before = sets.clone();
        for a in 0..sets.len() {
            for b in (0..sets.len()).filter(|&b| rules.sees(a, b)) {
                if sets[a].count_ones() == 1 {
                    sets[b] &= !sets[a];
                }
            }
        }
        for s in &rules.signs {
            let (low, high) = (sets[s.low], sets[s.high]);
            sets[s.low] = numbers(low).filter(|&l| numbers(high).any(|h| l < h)).fold(0, |set, d| set | bit(d));
            sets[s.high] = numbers(high).filter(|&h| numbers(low).any(|l| l < h)).fold(0, |set, d| set | bit(d));
        }
        for g in &rules.gaps {
            for [a, b] in [g.cells, [g.cells[1], g.cells[0]]] {
                let fits = |x: u8| numbers(sets[b]).any(|y| x != y && (x.abs_diff(y) == 1) == g.bar);
                sets[a] = numbers(sets[a]).filter(|&x| fits(x)).fold(0, |set, d| set | bit(d));
            }
        }
        if sets.contains(&0) {
            return 0;
        }
        if sets == before {
            break;
        }
    }
    let open = (0..sets.len()).filter(|&c| sets[c].count_ones() > 1);
    let Some(cell) = open.min_by_key(|&c| sets[c].count_ones()) else { return 1 };
    let mut found = 0;
    for number in numbers(sets[cell]) {
        sets[cell] = bit(number);
        found += count_solutions(rules, &sets);
        if found > 1 {
            break;
        }
    }
    found
}

fn check_puzzles(mode: Mode, size: usize) {
    for level in LEVELS {
        for seed in 0..25 {
            let Puzzle { rules, givens, solution, level: made } = generate(size, mode, level, &mut Rng::new(seed));
            let name = format!("{mode:?} {size} {level:?} seed {seed}");
            assert_eq!(made, level);
            for l in 0..size * 2 {
                assert_eq!(rules.line(l).iter().fold(0, |s, &c| s | bit(solution[c])), rules.all(), "{name}");
            }
            assert!(givens.iter().zip(&solution).all(|(&g, &s)| g == 0 || g == s), "{name}");
            assert!(rules.signs.iter().all(|s| rules.touch(s.low, s.high) && solution[s.low] < solution[s.high]), "{name}");
            if mode == Mode::Adjacent {
                assert_eq!(rules.gaps.len(), 2 * size * (size - 1), "{name}: every gap says something");
                assert!(rules.gaps.iter().all(|g| g.bar == (solution[g.cells[0]].abs_diff(solution[g.cells[1]]) == 1)), "{name}");
                // Bars read the same with every number counted from the other end.
                assert!(rules.signs.is_empty() && givens.iter().any(|&g| g != 0), "{name}");
            }
            let sets: Vec<u16> = givens.iter().map(|&g| if g == 0 { rules.all() } else { bit(g) }).collect();
            assert_eq!(count_solutions(&rules, &sets), 1, "{name}");

            let mut solver = Solver::new(&rules, &givens);
            assert!(solver.run(level.hardest(mode)), "{name}");
            assert_eq!(solver.values, solution, "{name}");
            if let Some(easier) = level.easier() {
                assert!(!Solver::new(&rules, &givens).run(easier.hardest(mode)), "{name} is too easy");
            }
        }
    }
}

// One test for each kind, so they run side by side.
#[test]
fn puzzles_of_4_are_unique_and_graded() {
    check_puzzles(Mode::Unequal, 4);
}
#[test]
fn puzzles_of_5_are_unique_and_graded() {
    check_puzzles(Mode::Unequal, 5);
}
#[test]
fn puzzles_of_6_are_unique_and_graded() {
    check_puzzles(Mode::Unequal, 6);
}
#[test]
fn puzzles_of_7_are_unique_and_graded() {
    check_puzzles(Mode::Unequal, 7);
}
#[test]
fn adjacent_puzzles_of_4_are_unique_and_graded() {
    check_puzzles(Mode::Adjacent, 4);
}
#[test]
fn adjacent_puzzles_of_5_are_unique_and_graded() {
    check_puzzles(Mode::Adjacent, 5);
}
#[test]
fn adjacent_puzzles_of_6_are_unique_and_graded() {
    check_puzzles(Mode::Adjacent, 6);
}
#[test]
fn adjacent_puzzles_of_7_are_unique_and_graded() {
    check_puzzles(Mode::Adjacent, 7);
}

fn kinds() -> impl Iterator<Item = (Mode, usize)> {
    MODES.into_iter().flat_map(|mode| SIZES.map(move |size| (mode, size)))
}

/// At every point in a solve, whatever any technique deduces must agree with the
/// one true solution, and with what it says it follows from.
#[test]
fn every_technique_is_sound() {
    let mut seen = [0; TECHNIQUES.len()];
    for (mode, size) in kinds() {
        for seed in 100..140 {
            let p = generate(size, mode, LEVELS[seed as usize % 3], &mut Rng::new(seed));
            let mut solver = Solver::new(&p.rules, &p.givens);
            while !solver.solved() {
                for step in TECHNIQUES.into_iter().filter_map(|t| solver.find(t)) {
                    seen[step.technique as usize] += 1;
                    if step.place != 0 {
                        assert_eq!(p.solution[step.cells[0]], step.place, "{step:?}");
                    } else {
                        assert!(!step.eliminate.is_empty(), "{step:?}");
                    }
                    for &(c, set) in &step.eliminate {
                        assert_eq!(set & bit(p.solution[c]), 0, "{step:?}");
                        assert_eq!(set & !solver.marks[c], 0, "{step:?}");
                    }
                    for &(c, set) in &step.because {
                        assert_eq!(set & solver.marks[c], 0, "{step:?} relies on something still possible");
                    }
                }
                let step = solver.next_step(Technique::Swordfish).expect("generated puzzles can be solved");
                solver.apply(&step);
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "techniques never exercised: {seen:?}");
}

/// What `because` lists has to be enough: with only that ruled out, and all else
/// still possible, the numbers a step rules out can't be used.
#[test]
fn a_step_needs_no_more_than_it_says() {
    for (mode, seed) in MODES.into_iter().flat_map(|mode| (0..60).map(move |seed| (mode, seed))) {
        let p = generate(5, mode, LEVELS[seed as usize % 3], &mut Rng::new(seed));
        let start = Solver::new(&p.rules, &p.givens);
        let mut now = start.clone();
        while let Some(step) = now.next_step(Technique::Swordfish) {
            if step.place != 0 {
                break;
            }
            let mut only = start.clone();
            for &(c, set) in &step.because {
                only.marks[c] &= !set;
            }
            // The same technique still rules them all out, though it may take a few steps.
            while let Some(s) = only.find(step.technique) {
                only.apply(&s);
            }
            for &(c, set) in &step.eliminate {
                assert_eq!(only.marks[c] & set, 0, "{mode:?} seed {seed}: {step:?}");
            }
            now.apply(&step);
        }
    }
}

/// `n` squares in a row, each higher than the last.
fn ladder(size: usize, n: usize) -> Rules {
    Rules { size, signs: (1..n).map(|i| Sign { low: i - 1, high: i }).collect(), ..Rules::default() }
}

#[test]
fn a_run_limits_both_of_its_ends() {
    let rules = ladder(5, 3);
    let mut solver = Solver::new(&rules, &[0; 25]);
    let step = solver.find(Technique::Run).unwrap();
    assert_eq!(step.cells, [0, 1, 2], "in order, ending with the one that limits the rest");
    assert_eq!(step.numbers, bit(5));
    assert_eq!(step.eliminate, [(0, bit(4) | bit(5)), (1, bit(5))]);
    solver.apply(&step);
    let step = solver.find(Technique::Run).unwrap();
    assert_eq!(step.cells, [2, 1, 0]);
    assert_eq!(step.numbers, bit(1));
    assert_eq!(step.eliminate, [(2, bit(1) | bit(2)), (1, bit(1))]);
    solver.apply(&step);
    assert!(solver.find(Technique::Run).is_none());
    assert_eq!(numbers(solver.marks[0]).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(numbers(solver.marks[1]).collect::<Vec<_>>(), [2, 3, 4]);
}

#[test]
fn a_square_higher_than_both_neighbors_is_at_least_3() {
    let rules = Rules { size: 5, signs: vec![Sign { low: 0, high: 1 }, Sign { low: 2, high: 1 }], ..Rules::default() };
    let mut solver = Solver::new(&rules, &[0; 25]);
    while let Some(step) = solver.find(Technique::Run) {
        solver.apply(&step);
    }
    assert_eq!(numbers(solver.marks[1]).collect::<Vec<_>>(), [2, 3, 4, 5]);
    let step = solver.find(Technique::Between).unwrap();
    assert_eq!((step.cells[0], step.numbers), (1, bit(3)));
    assert_eq!(step.eliminate, [(1, bit(2))]);
}

/// The first squares of a 5×5 grid's top row, with these between them.
fn top_row(bars: &[bool]) -> Rules {
    let gaps = bars.iter().enumerate().map(|(i, &bar)| Gap { cells: [i, i + 1], bar }).collect();
    Rules { size: 5, gaps, ..Rules::default() }
}

#[test]
fn what_is_left_across_a_bar_limits_a_square() {
    let rules = top_row(&[true]);
    let mut solver = Solver::new(&rules, &[0; 25]);
    assert!(solver.find(Technique::Bar).is_none());
    solver.marks[1] = bit(1) | bit(5);
    let step = solver.find(Technique::Bar).unwrap();
    assert_eq!((&step.cells[..], step.numbers), (&[0, 1][..], bit(1) | bit(3) | bit(5)));
    assert_eq!(step.because, [(1, bit(2) | bit(4))]);
}

#[test]
fn with_no_bar_a_square_keeps_its_distance() {
    let rules = top_row(&[false]);
    let mut solver = Solver::new(&rules, &[0; 25]);
    assert!(solver.find(Technique::Apart).is_none());
    solver.marks[1] = bit(2) | bit(4);
    let step = solver.find(Technique::Apart).unwrap();
    assert_eq!((&step.cells[..], step.numbers), (&[0, 1][..], bit(3)));
    assert_eq!(step.because, [(1, bit(1) | bit(5))]);
}

#[test]
fn bars_in_a_line_go_straight_up_or_down() {
    let rules = top_row(&[true, true, true, false]);
    let mut solver = Solver::new(&rules, &[0; 25]);
    let step = solver.find(Technique::Straight).unwrap();
    assert_eq!((&step.cells[..], &step.lines[..]), (&[0, 1, 2, 3][..], &[0][..]));
    // 1234, 2345, and both backward.
    assert_eq!(step.eliminate, [(0, bit(3)), (1, bit(1) | bit(5)), (2, bit(1) | bit(5)), (3, bit(3))]);
    assert!(step.because.is_empty());
    solver.apply(&step);
    // With no 1 at one end or 5 at the other, it can't go up from 1 or down from 4.
    solver.marks[0] &= !(bit(1) | bit(4));
    let step = solver.find(Technique::Straight).unwrap();
    assert_eq!(numbers(solver.marks[1] & !step.eliminate[0].1).collect::<Vec<_>>(), [3, 4]);
    // Around a corner, they can turn back.
    let bent = Rules { size: 5, gaps: vec![Gap { cells: [0, 1], bar: true }, Gap { cells: [1, 6], bar: true }], ..Rules::default() };
    assert!(Solver::new(&bent, &[0; 25]).find(Technique::Straight).is_none());
}

#[test]
fn broken_bars_and_missing_ones_are_found() {
    let rules = top_row(&[true, false]);
    let row = |numbers: [u8; 3]| [&numbers[..], &[0; 22]].concat();
    assert!(rules.broken(&row([1, 0, 3])).is_empty(), "nothing's wrong until both are in");
    assert!(rules.broken(&row([1, 2, 4])).is_empty());
    assert_eq!(rules.broken(&row([1, 4, 2])), [0]);
    assert_eq!(rules.broken(&row([1, 2, 3])), [1], "that needs a bar");
    assert_eq!(rules.broken(&row([1, 3, 4])), [0, 1]);
}

#[test]
fn placing_tidies_notes_across_a_gap() {
    let mut g = Game::new(6, Mode::Adjacent, Level::Medium, 2).unwrap();
    for bar in [true, false] {
        let open = |gap: &&Gap| gap.bar == bar && gap.cells.iter().all(|&c| g.values()[c] == 0);
        let [a, b] = g.rules().gaps.iter().find(open).unwrap().cells;
        g.fill_notes();
        assert!(g.place(a, 3, true));
        assert_eq!(g.notes()[b] & if bar { !beside(3) } else { beside(3) | bit(3) }, 0);
        assert!(g.restart());
    }
}

/// The path to a number holds together with everything it leaves out missing.
#[test]
fn hint_paths_stand_on_their_own() {
    for (mode, size) in kinds() {
        for seed in 0..30 {
            let p = generate(size, mode, LEVELS[seed as usize % 3], &mut Rng::new(seed));
            let mut solver = Solver::new(&p.rules, &p.givens);
            while !solver.solved() {
                let mut alone = solver.clone();
                let path = solver.path(Technique::Swordfish).expect("there's always a next number");
                for step in &path {
                    for &(c, set) in &step.because {
                        assert_eq!(alone.marks[c] & set, 0, "{mode:?} {size} seed {seed}: {step:?}");
                    }
                    alone.apply(step);
                }
                let last = path.last().unwrap();
                assert_eq!(p.solution[last.cells[0]], last.place);
                assert!(path[..path.len() - 1].iter().all(|s| s.place == 0 && !s.eliminate.is_empty()));
                solver = Solver::new(&p.rules, &alone.values);
            }
        }
    }
}

fn check_hints(level: Level) {
    for (mode, size) in kinds() {
        for seed in 0..12 {
            let mut rng = Rng::new(seed);
            let mut g = Game::new(size, mode, level, seed).unwrap();
            // Start from a variety of places: no notes, full notes, or sparse
            // notes, with some squares already filled.
            if seed % 3 == 1 {
                g.fill_notes();
            }
            for _ in 0..rng.below(size * 2) {
                let c = rng.below(size * size);
                if g.values()[c] == 0 {
                    if seed % 3 == 2 {
                        g.toggle_note(&[c], 1 + rng.below(size) as u8);
                    } else {
                        g.place(c, g.puzzle().solution[c], true);
                    }
                }
            }
            for step in 0.. {
                if g.solved() {
                    break;
                }
                assert!(step < 400, "{mode:?} {size} {level:?} seed {seed}: hints go round in circles");
                assert!(g.apply_hint(seed % 2 == 0), "{mode:?} {size} {level:?} seed {seed}: no hint");
                assert!(g.mistakes().is_empty());
            }
            assert!(g.hint().is_none());
        }
    }
}

#[test]
fn hints_finish_an_easy_game_from_any_point() {
    check_hints(Level::Easy);
}
#[test]
fn hints_finish_a_medium_game_from_any_point() {
    check_hints(Level::Medium);
}
#[test]
fn hints_finish_a_hard_game_from_any_point() {
    check_hints(Level::Hard);
}

fn blank(g: &Game) -> usize {
    g.puzzle().givens.iter().position(|&v| v == 0).unwrap()
}

#[test]
fn givens_cannot_be_changed() {
    let mut g = Game::new(5, Mode::Unequal, Level::Easy, 1).unwrap();
    let given = g.puzzle().givens.iter().position(|&v| v != 0).unwrap();
    assert!(!g.place(given, 1, true) && !g.erase(&[given]) && !g.toggle_note(&[given], 1));
    assert!(!g.place(99, 1, true) && !g.erase(&[99]) && !g.toggle_note(&[99], 1));
    assert!(!g.place(blank(&g), 6, true) && !g.place(blank(&g), 0, true));
    assert!(!g.can_undo());
}

#[test]
fn placing_tidies_notes_by_line_and_sign() {
    let mut g = Game::new(6, Mode::Unequal, Level::Medium, 2).unwrap();
    let sign = g.rules().signs.iter().copied().find(|s| g.values()[s.low] == 0 && g.values()[s.high] == 0).unwrap();
    g.fill_notes();
    let full = g.notes();
    assert!(g.place(sign.low, 3, true));
    let notes = g.notes();
    assert_eq!(notes[sign.high] & (bit(1) | bit(2) | bit(3)), 0, "nothing lower is left past the sign");
    assert!((0..36).all(|c| !g.rules().sees(c, sign.low) || notes[c] & bit(3) == 0));
    assert!(g.undo().len() > 1, "one undo takes back the number and the tidying");
    assert_eq!(g.notes(), full);
    assert!(!g.redo().is_empty());
    assert_eq!(g.notes(), notes);
    // The same number again takes it out.
    assert!(g.place(sign.low, 3, true));
    assert_eq!(g.values()[sign.low], 0);
}

#[test]
fn broken_rules_are_found() {
    let mut g = Game::new(5, Mode::Unequal, Level::Hard, 3).unwrap();
    let open = |s: &&Sign| g.values()[s.low] == 0 && g.values()[s.high] == 0;
    let (i, sign) = (0..).zip(&g.rules().signs).find(|(_, s)| open(s)).map(|(i, &s)| (i, s)).unwrap();
    assert!(g.broken().is_empty());
    g.place(sign.low, 4, false);
    assert!(!g.broken().contains(&i), "something can still go above a 4");
    g.place(sign.high, 2, false);
    assert!(g.broken().contains(&i));
    g.place(sign.high, 4, false);
    assert!(g.broken().contains(&i));
    assert!(g.clashes().contains(&sign.low) && g.clashes().contains(&sign.high));
    g.place(sign.high, 5, false);
    assert!(!g.broken().contains(&i));
    g.erase(&[sign.high]);
    g.place(sign.low, 5, false);
    assert!(g.broken().contains(&i), "nothing goes above a 5");
    g.erase(&[sign.low]);
    g.place(sign.high, 1, false);
    assert!(g.broken().contains(&i), "nothing goes below a 1");
}

#[test]
fn no_hint_follows_from_a_mistake() {
    let mut g = Game::new(5, Mode::Unequal, Level::Easy, 4).unwrap();
    let c = blank(&g);
    let right = g.puzzle().solution[c];
    g.place(c, right % 5 + 1, true);
    assert_eq!(g.mistakes(), [c]);
    assert!(g.hint().is_none() && !g.apply_hint(true));
}

#[test]
fn erasing_brings_notes_back() {
    let mut g = Game::new(4, Mode::Unequal, Level::Easy, 5).unwrap();
    let c = blank(&g);
    g.toggle_note(&[c], 2);
    g.place(c, 4, true);
    assert_eq!(g.notes()[c], 0);
    g.erase(&[c]);
    assert_eq!(g.notes()[c], bit(2));
    g.erase(&[c]);
    assert_eq!(g.notes()[c], 0);
}

#[test]
fn saves_round_trip_and_reject_damage() {
    for (mode, size) in kinds() {
        let mut g = Game::new(size, mode, Level::Medium, 6).unwrap();
        g.fill_notes();
        for _ in 0..12 {
            g.apply_hint(true);
        }
        g.undo();
        g.undo();
        let data = g.save();
        let mut back = Game::load(&data).expect("loads");
        assert_eq!((back.save(), back.puzzle()), (data.clone(), g.puzzle()));
        assert_eq!(back.redo(), g.redo());
        assert!(back.restart() && back.values() == g.puzzle().givens);
        back.undo();
        assert_eq!(back.values(), g.values());

        assert!((0..data.len()).all(|n| Game::load(&data[..n]).is_none()), "cut short");
        assert!(Game::load(&[&data[..], &[0]].concat()).is_none(), "too long");
        // Whatever loads after a byte changes must still be playable.
        for i in 0..data.len().min(400) {
            for value in [0, 1, 7, 8, 255] {
                let mut bad = data.clone();
                bad[i] = value;
                if let Some(mut g) = Game::load(&bad) {
                    g.hint();
                    g.undo();
                    g.redo();
                }
            }
        }
    }
}

#[test]
fn sizes_out_of_range_are_refused() {
    assert!(Game::new(3, Mode::Unequal, Level::Easy, 1).is_none() && Game::new(8, Mode::Adjacent, Level::Easy, 1).is_none());
}
