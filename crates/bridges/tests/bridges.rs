use dally_bridges::{generate, Game, Grid, Island, Level, Puzzle, Reason, Solver, Step, LEVELS, NONE};
use dally_rng::Rng;

/// Every size the game offers, both ways up.
const SIZES: [(usize, usize); 5] = [(7, 7), (8, 11), (11, 8), (10, 14), (14, 10)];

fn make(w: usize, h: usize, level: Level, seed: u64) -> Puzzle {
    generate(w, h, level, &mut Rng::new(seed)).unwrap()
}

/// From a drawing: `.` is sea, and a digit an island.
fn draw(rows: &[&str]) -> Option<Grid> {
    let squares = rows.iter().enumerate().flat_map(|(y, r)| r.chars().enumerate().map(move |(x, c)| (x, y, c)));
    let islands = squares.filter_map(|(x, y, c)| Some(Island { x, y, number: c.to_digit(10)? as u8 }));
    Grid::new(rows[0].len(), rows.len(), islands.collect())
}

/// The squares under a way, ends left out. Independent of `Way::crosses`.
fn under(g: &Grid, k: usize) -> Vec<(usize, usize)> {
    let [a, b] = g.ways[k].ends.map(|i| g.islands[i]);
    if a.y == b.y { (a.x + 1..b.x).map(|x| (x, a.y)).collect() } else { (a.y + 1..b.y).map(|y| (a.x, y)).collect() }
}

/// Whether the islands are all joined by the ways that are open.
fn joined(g: &Grid, open: &[bool]) -> bool {
    let mut group: Vec<usize> = (0..g.islands.len()).collect();
    for (way, _) in g.ways.iter().zip(open).filter(|(_, open)| **open) {
        let [a, b] = way.ends.map(|i| group[i]);
        group.iter_mut().filter(|n| **n == a).for_each(|n| *n = b);
    }
    group.iter().all(|&n| n == group[0])
}

/// Brute-force search for ways to fill in the board, and deliberately independent of the solver.
/// Only the numbers of the islands in `known` count, and only the ways in `order` are tried: the
/// rest can have anything. It stops after `most`.
struct Search<'a> {
    g: &'a Grid,
    known: Vec<bool>,
    order: Vec<usize>,
    /// The fewest and most each way can have.
    limits: Vec<(u8, u8)>,
    crosses: Vec<Vec<usize>>,
    most: usize,
}

impl<'a> Search<'a> {
    fn new(g: &'a Grid, known: Vec<bool>, limits: Vec<(u8, u8)>, most: usize) -> Self {
        let squares: Vec<_> = (0..g.ways.len()).map(|k| under(g, k)).collect();
        let crosses = (0..g.ways.len())
            .map(|a| (0..g.ways.len()).filter(|&b| a != b && squares[a].iter().any(|s| squares[b].contains(s))).collect())
            .collect();
        let order = (0..g.ways.len()).filter(|&k| g.ways[k].ends.iter().any(|&i| known[i])).collect();
        Search { g, known, order, limits, crosses, most }
    }

    fn run(&self) -> usize {
        let mut found = 0;
        self.go(0, &mut vec![None; self.g.ways.len()], &mut found);
        found
    }

    fn go(&self, at: usize, board: &mut Vec<Option<u8>>, found: &mut usize) {
        // What each way could still have.
        let room = |k: usize, board: &[Option<u8>]| {
            let crossed = self.crosses[k].iter().any(|&c| board[c].unwrap_or(self.limits[c].0) > 0);
            board[k].unwrap_or(if crossed { 0 } else { self.limits[k].1 })
        };
        // Only what's just changed can have gone wrong.
        if let Some(&k) = at.checked_sub(1).map(|n| &self.order[n]) {
            let near = self.crosses[k].iter().chain([&k]).flat_map(|&c| self.g.ways[c].ends);
            for i in near.filter(|&i| self.known[i]) {
                let ways = (0..self.g.ways.len()).filter(|&k| self.g.ways[k].ends.contains(&i));
                let (low, high) = ways.fold((0, 0), |(low, high), k| (low + board[k].unwrap_or(self.limits[k].0), high + room(k, board)));
                if low > self.g.islands[i].number || high < self.g.islands[i].number {
                    return;
                }
            }
            let open: Vec<bool> = (0..board.len()).map(|k| room(k, board) > 0).collect();
            if board[k] == Some(0) && !joined(self.g, &open) || board[k] > Some(0) && at.is_multiple_of(4) && !joined(self.g, &open) {
                return;
            }
        }
        let Some(&k) = self.order.get(at) else {
            let open: Vec<bool> = (0..board.len()).map(|k| room(k, board) > 0).collect();
            *found += joined(self.g, &open) as usize;
            return;
        };
        for n in self.limits[k].0..=self.limits[k].1 {
            if n == 0 || self.crosses[k].iter().all(|&c| board[c].unwrap_or(self.limits[c].0) == 0) {
                board[k] = Some(n);
                self.go(at + 1, board, found);
                board[k] = None;
                if *found >= self.most {
                    return;
                }
            }
        }
    }
}

fn count_solutions(g: &Grid) -> usize {
    Search::new(g, vec![true; g.islands.len()], vec![(0, 2); g.ways.len()], 2).run()
}

#[test]
fn counting_solutions_works() {
    let count = |rows: &[&str]| count_solutions(&draw(rows).unwrap());
    assert_eq!(count(&["1.1", "...", "..."]), 1);
    assert_eq!(count(&["2.1", "...", "..."]), 0);
    // Two pairs that aren't joined to each other.
    assert_eq!(count(&["1.1", "...", "1.1"]), 0);
    // A ring that can have its extra bridges on either pair of sides.
    assert_eq!(count(&["3.3", "...", "3.3"]), 2);
    assert_eq!(count(&["2.2", "...", "2.2"]), 1);
    // The two ways across the middle can't both be used.
    assert_eq!(count(&[".1.", "1.1", ".1."]), 0);
}

fn one_solution((w, h): (usize, usize)) {
    for seed in 0..45 {
        let level = LEVELS[seed as usize % 3];
        let p = make(w, h, level, seed);
        let at = format!("{w}x{h} seed {seed}");
        assert_eq!(p.level, level);
        assert!(p.grid.finished(&p.solution), "{at}");
        assert_eq!(Solver::new(&p.grid).solve(level).as_ref(), Some(&p.solution), "{at}");
        // No easier level gets there.
        for &easier in LEVELS.iter().filter(|&&l| l < level) {
            assert!(Solver::new(&p.grid).solve(easier).is_none(), "{at}");
        }
        assert_eq!(count_solutions(&p.grid), 1, "{at}");
    }
}
// One for each size, so they run side by side.
#[test]
fn small_puzzles_have_one_solution_and_logic_finds_it() {
    one_solution(SIZES[0]);
}
#[test]
fn medium_puzzles_have_one_solution_and_logic_finds_it() {
    one_solution(SIZES[1]);
}
#[test]
fn medium_puzzles_on_their_side_have_one_solution_and_logic_finds_it() {
    one_solution(SIZES[2]);
}
#[test]
fn large_puzzles_have_one_solution_and_logic_finds_it() {
    one_solution(SIZES[3]);
}
#[test]
fn large_puzzles_on_their_side_have_one_solution_and_logic_finds_it() {
    one_solution(SIZES[4]);
}

#[test]
fn islands_fill_the_grid_with_room_between_them() {
    for (w, h) in SIZES {
        for seed in 0..12 {
            let g = make(w, h, LEVELS[seed as usize % 3], seed).grid;
            for edge in [|i: &Island, _, _| i.x == 0, |i: &Island, w, _| i.x == w - 1, |i: &Island, _, _| i.y == 0, |i: &Island, _, h| i.y == h - 1] {
                assert!(g.islands.iter().any(|i| edge(i, w, h)));
            }
            assert!((0..g.ways.len()).all(|k| !under(&g, k).is_empty()));
        }
    }
}

#[test]
fn ways_run_between_neighbors_and_know_what_they_cross() {
    let g = draw(&["2.3.1", ".....", "1...1", ".....", "..1.."]).unwrap();
    let ends: Vec<_> = g.ways.iter().map(|w| w.ends).collect();
    assert_eq!(ends, [[0, 1], [0, 3], [1, 2], [1, 5], [2, 4], [3, 4]]);
    assert_eq!(g.ways[3].crosses, [5]);
    assert_eq!(g.ways[5].crosses, [3]);
    assert_eq!(g.ways.iter().map(|w| w.most).collect::<Vec<_>>(), [2, 1, 1, 1, 1, 1]);
    for (w, h) in SIZES {
        let g = make(w, h, Level::Hard, 3).grid;
        let squares: Vec<_> = (0..g.ways.len()).map(|k| under(&g, k)).collect();
        for (k, way) in g.ways.iter().enumerate() {
            let meets: Vec<usize> = (0..g.ways.len()).filter(|&o| o != k && squares[k].iter().any(|s| squares[o].contains(s))).collect();
            assert_eq!(way.crosses, meets);
        }
    }
    // Side by side, off the scale, and too few.
    assert!(draw(&["11.", "...", "..."]).is_none());
    assert!(draw(&["9.1", "...", "..."]).is_none());
    assert!(draw(&["1..", "...", "..."]).is_none());
}

/// Play some of the way there at random, with marks where there's no bridge.
fn wander(game: &mut Game, rng: &mut Rng) {
    let solution = game.puzzle().solution.clone();
    for _ in 0..rng.below(solution.len()) {
        let k = rng.below(solution.len());
        let n = match solution[k] {
            0 => NONE,
            n => 1 + rng.below(n as usize) as u8,
        };
        game.fill(&[(k, n)]);
    }
}

/// Every hint has to agree with the one true solution, from wherever the player has got to,
/// change something, and follow from no more than it says.
fn hints(size: (usize, usize)) {
    let mut seen = [0; 4];
    for seed in 0..36 {
        let mut game = Game::new(size.0, size.1, LEVELS[seed as usize % 3], seed).unwrap();
        let solution = game.puzzle().solution.clone();
        // Some from the start, and some from partway.
        if seed % 2 == 1 {
            wander(&mut game, &mut Rng::new(seed));
        }
        while !game.solved() {
            let step = game.hint().expect("there's always a next step");
            assert!(!step.ways.is_empty());
            for &(k, n) in &step.ways {
                let has = game.board()[k];
                assert!(if n == NONE { solution[k] == 0 && has == 0 } else { solution[k] >= n && has < n }, "{step:?}");
            }
            assert!(step.ways.iter().all(|w| w.1 == NONE) || step.ways.iter().all(|w| w.1 != NONE));
            follows(&game, &step);
            seen[step.reason as usize] += 1;
            assert!(game.fill(&step.ways));
            assert_eq!(game.clashes(), Default::default());
        }
        assert!(game.hint().is_none() && game.mistakes().is_empty() && game.clashes() == Default::default());
    }
    assert!([0, 2, 3].iter().all(|&r| seen[r] > 0), "{seen:?}");
}

/// With every other number gone, there's no way to do the opposite.
fn follows(game: &Game, step: &Step) {
    let g = game.grid();
    let known: Vec<bool> = (0..g.islands.len()).map(|i| step.islands.contains(&i)).collect();
    let limits: Vec<(u8, u8)> = game.board().iter().map(|&b| if b == NONE { (0, 0) } else { (b, 2) }).collect();
    for &(k, n) in &step.ways {
        let mut limits = limits.clone();
        limits[k] = if n == NONE { (1, 2) } else { (limits[k].0, n - 1) };
        assert_eq!(Search::new(g, known.clone(), limits, 1).run(), 0, "{step:?}");
    }
}
#[test]
fn hints_follow_on_small_puzzles() {
    hints(SIZES[0]);
}
#[test]
fn hints_follow_on_medium_puzzles() {
    hints(SIZES[1]);
}
#[test]
fn hints_follow_on_large_puzzles() {
    hints(SIZES[3]);
}

#[test]
fn each_reason_is_found() {
    let first = |rows: &[&str], marks: &[[usize; 2]]| {
        let g = draw(rows).unwrap();
        let board: Vec<u8> = g.ways.iter().map(|w| if marks.contains(&w.ends) { NONE } else { 0 }).collect();
        let step = Solver::new(&g).next(&board).unwrap();
        let ways: Vec<_> = step.ways.iter().map(|&(k, n)| (g.ways[k].ends, n)).collect();
        (step.reason, ways, step.islands, step.group.iter().collect::<Vec<_>>())
    };
    // Two ways that take two each, so there's at least one on both.
    assert_eq!(first(&["3.3", "...", "3.3"], &[]), (Reason::Needed, vec![([0, 1], 1), ([0, 2], 1)], vec![0], vec![]));
    // Two between any pair of these would finish both, and leave the others out.
    let (reason, ways, islands, group) = first(&["2.2", "...", "2.2"], &[]);
    assert_eq!((reason, ways, islands[0]), (Reason::Apart, vec![([0, 1], 1), ([0, 2], 1)], 0));
    assert!(group.contains(&0));
    // Two squares, with one of the ways between them ruled out.
    let (reason, ways, _, group) = first(&["2.3.3.2", ".......", "2.2.2.2"], &[[5, 6]]);
    assert_eq!((reason, ways, group), (Reason::Link, vec![([1, 2], 1)], vec![0, 1, 4, 5]));
}

/// The four sides of a square, in the order 0-1, 0-2, 1-3, 2-3.
fn square(numbers: [u8; 4]) -> Option<Game> {
    let [a, b, c, d] = numbers;
    Game::load(&[&[1, 3, 3, a, 0, b, 0, 0, 0, c, 0, d][..], &[0; 12]].concat())
}

#[test]
fn broken_rules_are_found() {
    let play = |ways: &[(usize, u8)]| {
        let mut game = square([4, 3, 3, 2]).unwrap();
        assert!(game.fill(ways));
        game.clashes()
    };
    assert_eq!(play(&[(0, 2)]), Default::default());
    // Too many at the last.
    assert!(play(&[(2, 2), (3, 1)]).islands.contains(&3));
    // Not enough room left at either end.
    assert_eq!(play(&[(0, NONE)]).islands, [0, 1]);
}

#[test]
fn a_group_thats_cut_off_is_found() {
    let mut found = 0;
    for seed in 0..60 {
        let mut game = Game::new(7, 7, LEVELS[1 + seed as usize % 2], seed).unwrap();
        // Two islands with the same number, joined by all of it.
        let g = game.grid().clone();
        for (k, way) in g.ways.iter().enumerate() {
            let [a, b] = way.ends;
            if g.number(a) == g.number(b) && g.number(a) <= 2 && game.fill(&[(k, g.number(a) as u8)]) {
                let clashes = game.clashes();
                let near = clashes.islands.contains(&a) || clashes.islands.contains(&b);
                assert!(near || clashes.cut_off == [a, b], "seed {seed}: {clashes:?}");
                found += 1;
                game.undo();
            }
        }
    }
    assert!(found > 0);
}

#[test]
fn bridges_never_cross_and_never_top_their_numbers() {
    for seed in 0..20 {
        let mut game = Game::new(10, 14, LEVELS[seed as usize % 3], seed).unwrap();
        let g = game.grid().clone();
        for (k, way) in g.ways.iter().enumerate() {
            assert_eq!(game.fill(&[(k, 2)]), way.most == 2);
            game.restart();
            game.fill(&[(k, 1)]);
            for &c in &way.crosses {
                assert!(game.blocked().contains(&c));
                assert!(!game.fill(&[(c, 1)]));
                assert!(game.fill(&[(c, NONE)]), "a mark is fine there");
            }
            game.restart();
        }
    }
}

#[test]
fn random_play_holds_together() {
    for (n, (w, h)) in SIZES.into_iter().enumerate() {
        let mut game = Game::new(w, h, LEVELS[n % 3], n as u64).unwrap();
        let ways = game.grid().ways.len();
        let mut rng = Rng::new(n as u64 + 100);
        let mut history = vec![game.board().to_vec()];
        for _ in 0..200 {
            let picks: Vec<(usize, u8)> = (0..1 + rng.below(3)).map(|_| (rng.below(ways + 2), rng.below(5) as u8)).collect();
            if game.fill(&picks) {
                history.push(game.board().to_vec());
            }
            game.clashes();
        }
        assert!(history.len() > 20);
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
        game.fill(&step.ways);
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
        let mut game = Game::new(w, h, Level::Medium, 5).unwrap();
        let s = game.puzzle().solution.clone();
        let most = |k: usize| game.grid().ways[k].most;
        let single = (0..s.len()).find(|&k| s[k] == 1 && most(k) == 2).unwrap();
        let double = (0..s.len()).find(|&k| s[k] == 2).unwrap();
        // One of the two is only unfinished.
        assert!(game.fill(&[(double, 1)]) && game.mistakes().is_empty() && game.hint().is_some());
        assert!(game.fill(&[(double, NONE)]) && game.fill(&[(single, 2)]));
        assert_eq!(game.mistakes(), [single.min(double), single.max(double)]);
        assert!(game.hint().is_none());
        assert!(game.clear_mistakes());
        assert!(game.mistakes().is_empty() && game.hint().is_some());
    }
}

/// Tapping on to a mark is one move, and ends where it started if it comes back around.
#[test]
fn refilling_is_one_move() {
    let mut game = Game::new(8, 11, Level::Easy, 2).unwrap();
    let g = game.grid().clone();
    // Two that don't cross.
    let a = (0..g.ways.len()).find(|&k| g.ways[k].most == 2).unwrap();
    let b = (0..g.ways.len()).find(|&k| k != a && g.ways[k].most == 2 && !g.ways[a].crosses.contains(&k)).unwrap();
    game.fill(&[(a, 1)]);
    let start = game.board().to_vec();
    game.fill(&[(b, 1)]);
    game.refill(&[(b, 2)]);
    game.refill(&[(b, NONE)]);
    assert_eq!(game.board()[b], NONE);
    assert_eq!(game.undo(), [b]);
    assert_eq!(game.board(), start);
    game.redo();
    assert!(!game.refill(&[(b, 0)]));
    assert_eq!(game.board(), start);
    // The move before was on another way, so it stays.
    game.refill(&[(b, 1)]);
    game.undo();
    assert_eq!(game.board(), start);
}
