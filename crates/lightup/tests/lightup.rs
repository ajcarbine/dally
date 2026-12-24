use dally_lightup::{generate, Game, Grid, Level, Puzzle, Reason, Set, Solver, Square, BULB, EMPTY, LEVELS, MARK};
use dally_rng::Rng;

/// Every size the game offers, both ways up.
const SIZES: [(usize, usize); 4] = [(7, 7), (10, 10), (10, 14), (14, 10)];

fn make(w: usize, h: usize, level: Level, seed: u64) -> Puzzle {
    generate(w, h, level, &mut Rng::new(seed)).unwrap()
}

/// From a drawing: `.` is open, `#` a plain wall, and a digit a numbered one.
fn draw(rows: &[&str]) -> Grid {
    let square = |c: char| match c {
        '.' => Square::Open,
        '#' => Square::Wall(None),
        n => Square::Wall(Some(n.to_digit(10).unwrap() as u8)),
    };
    Grid::new(rows[0].len(), rows.len(), rows.iter().flat_map(|r| r.chars().map(square)).collect()).unwrap()
}

/// What a bulb lights, walked out one square at a time. Independent of `Grid::reach`.
fn beam(g: &Grid, from: usize) -> Vec<usize> {
    let mut out = vec![from];
    for (dx, dy) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
        let (mut x, mut y) = ((from % g.w) as i32 + dx, (from / g.w) as i32 + dy);
        while x >= 0 && y >= 0 && x < g.w as i32 && y < g.h as i32 && g.squares[y as usize * g.w + x as usize] == Square::Open {
            out.push(y as usize * g.w + x as usize);
            (x, y) = (x + dx, y + dy);
        }
    }
    out
}

/// Brute-force count of solutions, up to 2. It takes the first dark square and tries each
/// bulb that could light it, and it's deliberately independent of the solver.
fn count_solutions(g: &Grid) -> usize {
    struct Search<'a> {
        g: &'a Grid,
        beams: Vec<Vec<usize>>,
        walls: Vec<Vec<usize>>,
        found: Vec<Vec<usize>>,
    }
    impl Search<'_> {
        /// `light` counts the bulbs on each square. `out` is where there's to be none.
        fn go(&mut self, bulbs: &mut Vec<usize>, light: &mut Vec<u32>, out: &mut Vec<bool>) {
            for (wall, sides) in self.walls.iter().enumerate() {
                let Square::Wall(Some(n)) = self.g.squares[wall] else { continue };
                let has = sides.iter().filter(|c| bulbs.contains(c)).count();
                let could = sides.iter().filter(|&&c| light[c] == 0 && !out[c]).count();
                if has > n as usize || has + could < n as usize {
                    return;
                }
            }
            let Some(dark) = (0..light.len()).find(|&c| self.g.squares[c] == Square::Open && light[c] == 0) else {
                let mut all = bulbs.clone();
                all.sort_unstable();
                self.found.push(all);
                return;
            };
            let was = out.clone();
            for b in self.beams[dark].clone() {
                if light[b] > 0 || out[b] {
                    continue;
                }
                bulbs.push(b);
                self.beams[b].iter().for_each(|&c| light[c] += 1);
                self.go(bulbs, light, out);
                self.beams[b].iter().for_each(|&c| light[c] -= 1);
                bulbs.pop();
                // The rest of the ways don't have a bulb here, so none is counted twice.
                out[b] = true;
                if self.found.len() > 1 {
                    break;
                }
            }
            *out = was;
        }
    }
    let all = 0..g.squares.len();
    let near = |c: usize| {
        let (x, y) = (c % g.w, c / g.w);
        let mut v = Vec::new();
        if x > 0 { v.push(c - 1) }
        if y > 0 { v.push(c - g.w) }
        if x + 1 < g.w { v.push(c + 1) }
        if y + 1 < g.h { v.push(c + g.w) }
        v.retain(|&d| g.squares[d] == Square::Open);
        v
    };
    let mut search = Search { g, beams: all.clone().map(|c| beam(g, c)).collect(), walls: all.clone().map(near).collect(), found: vec![] };
    search.go(&mut vec![], &mut vec![0; all.len()], &mut vec![false; all.len()]);
    search.found.len()
}

#[test]
fn counting_solutions_works() {
    // One bulb anywhere lights a strip.
    assert_eq!(count_solutions(&draw(&["...", "###", "###"])), 2);
    assert_eq!(count_solutions(&draw(&["..#", "#0#", "###"])), 1);
    assert_eq!(count_solutions(&draw(&["..#", "#1#", "###"])), 1);
    assert_eq!(count_solutions(&draw(&["..#", "#2#", "###"])), 0);
}

#[test]
fn puzzles_have_one_solution_and_logic_finds_it() {
    for (w, h) in SIZES {
        for seed in 0..60 {
            let level = LEVELS[seed as usize % 3];
            let p = make(w, h, level, seed);
            let at = format!("{w}x{h} seed {seed}");
            assert_eq!(p.level, level);
            assert!(p.grid.finished(p.solution), "{at}");
            assert_eq!(Solver::new(&p.grid).solve(level), Some(p.solution), "{at}");
            // No easier level gets there.
            for &easier in LEVELS.iter().filter(|&&l| l < level) {
                assert!(Solver::new(&p.grid).solve(easier).is_none(), "{at}");
            }
            assert_eq!(count_solutions(&p.grid), 1, "{at}");
        }
    }
}

#[test]
fn walls_are_symmetrical_and_leave_no_square_alone() {
    for (w, h) in SIZES {
        for seed in 0..30 {
            let g = make(w, h, Level::Easy, seed).grid;
            let wall = |c: usize| g.squares[c] != Square::Open;
            let all = 0..w * h;
            let turned = all.clone().all(|c| wall(c) == wall(w * h - 1 - c));
            assert!(turned || all.clone().all(|c| wall(c) == wall(c / w * w + w - 1 - c % w)));
            assert!(all.clone().filter(|&c| !wall(c)).all(|c| beam(&g, c).len() > 1));
        }
    }
}

#[test]
fn light_stops_at_walls() {
    let g = draw(&["..#.", "....", ".1..", "...."]);
    for c in 0..16 {
        let expected: Set = if g.open.contains(c) { beam(&g, c).into_iter().collect() } else { Set::default() };
        assert_eq!(g.reach[c], expected, "square {c}");
    }
    assert_eq!(g.reach[1].iter().collect::<Vec<_>>(), [0, 1, 5]);
    assert_eq!(g.sides[9].iter().collect::<Vec<_>>(), [5, 8, 10, 13]);
    assert_eq!(g.numbers().collect::<Vec<_>>(), [(9, 1)]);
}

/// Every hint has to agree with the one true solution, from wherever the player has got to,
/// and change something.
#[test]
fn hints_are_sound_and_finish_the_puzzle() {
    let mut seen = [0; 6];
    for (w, h) in SIZES {
        for seed in 0..60 {
            let mut game = Game::new(w, h, LEVELS[seed as usize % 3], seed).unwrap();
            let solution = game.puzzle().solution;
            let mut rng = Rng::new(seed);
            for _ in 0..rng.below(w * h / 3) {
                let c = rng.below(w * h);
                game.fill(&[c], if solution.contains(c) { BULB } else { MARK });
            }
            while !game.solved() {
                let step = game.hint().expect("there's always a next step");
                assert!(!step.squares.is_empty());
                assert!(!step.numbers.is_empty() || step.dark.is_some(), "{step:?}");
                let lit = game.lit();
                for &c in &step.squares {
                    assert_eq!(solution.contains(c), step.what == BULB, "{step:?}");
                    assert!(game.board()[c] == EMPTY && !lit.contains(&c), "{step:?}");
                }
                assert!(step.dark.is_none_or(|c| !lit.contains(&c)), "{step:?}");
                seen[step.reason as usize] += 1;
                assert!(game.fill(&step.squares, step.what));
                assert_eq!(game.clashes(), Default::default());
            }
            assert!(game.hint().is_none() && game.mistakes().is_empty() && game.clashes() == Default::default());
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

/// What a hint names is enough. With every other number gone, and only its dark square needing
/// light, putting the opposite there can't be made to work.
#[test]
fn hints_name_all_the_reasons() {
    for (w, h) in SIZES {
        for seed in 0..24 {
            let mut game = Game::new(w, h, LEVELS[seed as usize % 3], seed).unwrap();
            while let Some(step) = game.hint() {
                let g = game.grid();
                let set = |what: u8| -> Set { (0..w * h).filter(|&c| game.board()[c] == what).collect() };
                let (bulbs, marks) = (set(BULB), set(MARK));
                let free = g.open - g.lit(bulbs) - marks;
                for &c in &step.squares {
                    // Only squares near what it names matter, so try every way to fill those.
                    let near = step.numbers.iter().fold(Set::default(), |s, &n| s | g.sides[n]);
                    let near = near | step.dark.map_or(Set::default(), |d| g.reach[d]);
                    let near: Vec<usize> = ((near & free) - [c].into_iter().collect()).iter().collect();
                    let works = |more: Set| {
                        let all = bulbs | more | if step.what == MARK { [c].into_iter().collect() } else { Set::default() };
                        all.iter().all(|b| (g.reach[b] & all).len() == 1)
                            && g.numbers().filter(|(n, _)| step.numbers.contains(n)).all(|(n, k)| (g.sides[n] & all).len() == k)
                            && step.dark.is_none_or(|d| g.lit(all).contains(d))
                    };
                    // More than one bulb in a line never works, so few are ever needed.
                    fn any(near: &[usize], more: Set, works: &dyn Fn(Set) -> bool, left: usize) -> bool {
                        works(more)
                            || left > 0
                                && (0..near.len()).any(|i| any(&near[i + 1..], more | [near[i]].into_iter().collect(), works, left - 1))
                    }
                    assert!(!any(&near, Set::default(), &works, 4), "{w}x{h} seed {seed} {step:?}");
                }
                game.fill(&step.squares, step.what);
            }
            assert!(game.solved());
        }
    }
}

#[test]
fn each_reason_is_found() {
    let first = |rows: &[&str], board: &[u8]| Solver::new(&draw(rows)).next(board).unwrap();
    let step = first(&["#2.", "...", "..."], &[0; 9]);
    assert_eq!((step.reason, step.squares, step.what, step.numbers), (Reason::Needed, vec![2, 4], BULB, vec![1]));
    let step = first(&["0..", ".#.", "..."], &[0; 9]);
    assert_eq!((step.reason, step.squares, step.what, step.numbers), (Reason::Full, vec![1, 3], MARK, vec![0]));
    // Marked squares still need light.
    let step = first(&["..#", "###", "###"], &[MARK, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!((step.reason, step.squares, step.what, step.dark), (Reason::Only, vec![1], BULB, Some(0)));
    // A bulb diagonal to a 3 would light two of its sides.
    let step = first(&[".....", ".....", "..3..", ".....", "....."], &[0; 25]);
    assert_eq!((step.reason, step.what, step.numbers), (Reason::Blocks, MARK, vec![12]));
}

#[test]
fn broken_rules_are_found() {
    // The middle is a 1. Bulbs go at 0 and 5.
    let walls = [0, 0, 1, 0, 3, 0, 0, 1, 1];
    let board = |bulbs: &[usize], marks: &[usize]| {
        let what = |c| if bulbs.contains(&c) { BULB } else if marks.contains(&c) { MARK } else { EMPTY };
        let data = [vec![1, 3, 3], walls.to_vec(), (0..9).map(what).collect(), vec![0; 8]].concat();
        Game::load(&data).unwrap().clashes()
    };
    assert_eq!(board(&[], &[]), Default::default());
    assert_eq!(board(&[0, 5], &[]), Default::default());
    assert_eq!(board(&[0, 6], &[]).bulbs, [0, 6]);
    // Too many, then too few squares left, whether they're marked or lit.
    assert_eq!(board(&[1, 3], &[]).numbers, [4]);
    assert_eq!(board(&[1], &[]).numbers, []);
    assert_eq!(board(&[], &[1, 3]).numbers, []);
    assert_eq!(board(&[], &[1, 3, 5]).numbers, [4]);
    assert_eq!(board(&[0], &[5]).numbers, [4]);
}

#[test]
fn finished_numbers_are_done() {
    for seed in 0..12 {
        let mut game = Game::new(7, 7, LEVELS[seed as usize % 3], seed).unwrap();
        assert!(game.done().is_empty(), "not even a 0 is done to begin with");
        while let Some(step) = game.hint() {
            game.fill(&step.squares, step.what);
        }
        assert_eq!(game.done(), game.grid().numbers().map(|(wall, _)| wall).collect::<Vec<_>>());
    }
}

#[test]
fn random_play_holds_together() {
    for (k, (w, h)) in SIZES.into_iter().enumerate() {
        let mut game = Game::new(w, h, LEVELS[k % 3], k as u64).unwrap();
        let open = game.grid().open;
        let mut rng = Rng::new(k as u64 + 100);
        let mut history = vec![game.board().to_vec()];
        for _ in 0..200 {
            let squares: Vec<usize> = (0..1 + rng.below(4)).map(|_| rng.below(w * h + 3)).collect();
            if game.fill(&squares, rng.below(4) as u8) {
                history.push(game.board().to_vec());
            }
            assert!(game.board().iter().enumerate().all(|(c, &b)| b == EMPTY || open.contains(c)));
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
    let mut game = Game::new(7, 7, Level::Medium, 3).unwrap();
    for _ in 0..4 {
        let step = game.hint().unwrap();
        game.fill(&step.squares, step.what);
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
            g.done();
            g.undo();
            g.redo();
            g.redo();
        }
    }
}

#[test]
fn mistakes_are_found_and_cleared() {
    for (w, h) in SIZES {
        let mut game = Game::new(w, h, Level::Easy, 5).unwrap();
        let s = game.puzzle().solution;
        let rest = game.grid().open - s;
        let (bulb, empty) = (s.iter().next().unwrap(), rest.iter().next().unwrap());
        game.fill(&[bulb], BULB);
        game.fill(&[empty], MARK);
        assert!(game.mistakes().is_empty() && game.hint().is_some());
        game.fill(&[bulb], MARK);
        game.fill(&[empty], BULB);
        assert_eq!(game.mistakes(), [bulb.min(empty), bulb.max(empty)]);
        assert!(game.hint().is_none());
        assert!(game.clear_mistakes());
        assert!(game.mistakes().is_empty() && game.hint().is_some());
    }
}

/// Tapping on to a mark is one move, and ends where it started if it comes back around.
#[test]
fn refilling_is_one_move() {
    let mut game = Game::new(7, 7, Level::Easy, 2).unwrap();
    let mut open = game.grid().open.iter();
    let (a, b) = (open.next().unwrap(), open.next().unwrap());
    game.fill(&[a], MARK);
    let start = game.board().to_vec();
    game.fill(&[b], BULB);
    game.refill(&[b], MARK);
    assert_eq!(game.board()[b], MARK);
    assert_eq!(game.undo(), [b]);
    assert_eq!(game.board(), start);
    game.redo();
    assert!(!game.refill(&[b], EMPTY));
    assert_eq!(game.board(), start);
    // The move before was on another square, so it stays.
    game.refill(&[b], BULB);
    game.undo();
    assert_eq!(game.board(), start);
}
