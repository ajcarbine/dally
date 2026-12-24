use dally_loopy::{generate, tiling, Game, Grid, Kind, Level, Puzzle, Reason, Shape, Solver, KINDS, LEVELS, LINE, NONE, OPEN};
use dally_rng::Rng;

/// Every board type the game offers, at every size, both ways up, and a few parts of those
/// that never repeat.
fn shapes(kind: Kind) -> Vec<Shape> {
    // Enough parts of them to meet the rare awkward edge.
    let patches = if kind.aperiodic() { 0..150 } else { 0..1 };
    let sizes = move |patch: u16| (0..3).flat_map(move |s| [true, false].map(|tall| Shape::sized(kind, s, tall, patch.wrapping_mul(401))));
    let mut out: Vec<Shape> = Vec::new();
    if kind == Kind::Hats {
        // Two hats at its edge once met at only a corner, and the loop could split there.
        out.push(Shape { kind, w: 230, h: 150, patch: 7931 });
    }
    for shape in patches.flat_map(sizes) {
        if !out.contains(&shape) {
            out.push(shape);
        }
    }
    out
}

/// Share the work out, since most of these tests are the same thing for every board type.
fn each_kind(work: impl Fn(Kind) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(&kind) = KINDS.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    work(kind);
                }
            });
        }
    });
}

#[test]
fn boards_have_no_gaps_or_overlaps() {
    each_kind(|kind| {
        for shape in shapes(kind) {
            let grid = Grid::new(shape).unwrap();
            let at = |d: usize| grid.dots[d].at;
            let outer = |e: usize| grid.edges[e].faces.contains(&grid.outside());
            assert!(grid.faces.len() >= 7, "{shape:?} has {} faces", grid.faces.len());
            // In one piece, with no holes.
            assert_eq!(grid.dots.len() + grid.faces.len(), grid.edges.len() + 1, "{shape:?}");
            // No edge has more than the two faces it lists.
            let sides: usize = grid.faces.iter().map(|f| f.edges.len()).sum();
            let rim = (0..grid.edges.len()).filter(|&e| outer(e)).count();
            // It never touches itself: the line around it goes through each dot once.
            let mut through = vec![0; grid.dots.len()];
            (0..grid.edges.len()).filter(|&e| outer(e)).for_each(|e| grid.edges[e].dots.iter().for_each(|&d| through[d] += 1));
            assert!(through.iter().all(|&n| n == 0 || n == 2), "{shape:?} touches itself");
            assert_eq!(sides + rim, 2 * grid.edges.len(), "{shape:?}");
            // The faces fill the line around the board exactly. Walk it to find what it holds.
            let mut poly = Vec::new();
            let first = (0..grid.edges.len()).find(|&e| outer(e)).unwrap();
            let (mut e, mut d) = (first, grid.edges[first].dots[0]);
            loop {
                poly.push(at(d));
                let [a, b] = grid.edges[e].dots;
                d = if d == a { b } else { a };
                let on: Vec<usize> = grid.dots[d].edges.iter().copied().filter(|&o| outer(o)).collect();
                assert_eq!(on.len(), 2, "{shape:?} touches itself");
                e = if on[0] == e { on[1] } else { on[0] };
                if e == first {
                    break;
                }
            }
            assert_eq!(poly.len(), rim, "{shape:?}");
            let corners = |f: &dally_loopy::grid::Face| f.dots.iter().map(|&d| at(d)).collect::<Vec<_>>();
            let filled: f64 = grid.faces.iter().map(|f| tiling::area(&corners(f))).sum();
            assert!((filled - tiling::area(&poly).abs()).abs() < 1e-6, "{shape:?}");
            // Numbers have room, and edges aren't too short to tap.
            assert!(grid.faces.iter().all(|f| f.room > 0.2), "{shape:?}");
            assert!(grid.edges.iter().all(|e| at(e.dots[0]).far(at(e.dots[1])) > 0.7), "{shape:?}");
        }
    });
}

#[test]
fn dots_and_faces_agree_about_corners() {
    each_kind(|kind| {
        for shape in shapes(kind) {
            let grid = Grid::new(shape).unwrap();
            for (d, dot) in grid.dots.iter().enumerate() {
                let n = dot.edges.len();
                assert_eq!(n, grid.edges.iter().filter(|e| e.dots.contains(&d)).count());
                assert_eq!(n, dot.corners.len());
                for i in 0..n {
                    let corner = grid.corners[dot.corners[i]];
                    // An inner corner's edges are in the face's order, which is the other way around.
                    assert_eq!([dot.edges[i], dot.edges[(i + n - 1) % n]], corner.edges, "{shape:?} dot {d}");
                    assert!(corner.edges.iter().all(|&e| grid.edges[e].faces.contains(&corner.face)));
                }
            }
            for (f, face) in grid.faces.iter().enumerate() {
                for i in 0..face.edges.len() {
                    let n = face.edges.len();
                    assert!(grid.dots[face.dots[i]].corners.contains(&face.corners[i]));
                    let corner = grid.corners[face.corners[i]];
                    assert_eq!((corner.face, corner.edges), (f, [face.edges[(i + n - 1) % n], face.edges[i]]));
                }
            }
        }
    });
}

/// Brute-force count of solutions, up to 2. Deliberately independent of the solver.
fn count_solutions(p: &Puzzle) -> usize {
    struct Search<'a> {
        p: &'a Puzzle,
        state: Vec<u8>,
        /// Lines, then edges not yet tried, for each dot and each face.
        dots: Vec<(usize, usize)>,
        faces: Vec<(usize, usize)>,
        found: usize,
    }
    impl Search<'_> {
        fn fits(&self, e: usize) -> bool {
            let edge = &self.p.grid.edges[e];
            let dot = |&d: &usize| match self.dots[d] {
                (0 | 2, _) => true,
                (1, left) => left > 0,
                _ => false,
            };
            let face = |&f: &usize| {
                let Some(Some(clue)) = self.p.clues.get(f) else { return true };
                let ((lines, left), clue) = (self.faces[f], *clue as usize);
                lines <= clue && clue <= lines + left
            };
            edge.dots.iter().all(dot) && edge.faces.iter().all(face)
        }
        fn one_loop(&self) -> bool {
            let lines: Vec<usize> = (0..self.state.len()).filter(|&e| self.state[e] == LINE).collect();
            let mut reached = vec![false; self.dots.len()];
            let Some(&first) = lines.first() else { return false };
            reached[self.p.grid.edges[first].dots[0]] = true;
            for _ in &lines {
                for &e in &lines {
                    let [a, b] = self.p.grid.edges[e].dots;
                    if reached[a] || reached[b] {
                        reached[a] = true;
                        reached[b] = true;
                    }
                }
            }
            lines.iter().all(|&e| reached[self.p.grid.edges[e].dots[0]])
        }
        fn go(&mut self, order: &[usize]) {
            let Some((&e, rest)) = order.split_first() else {
                self.found += usize::from(self.one_loop());
                return;
            };
            let edge = self.p.grid.edges[e].clone();
            for what in [LINE, NONE] {
                let on = usize::from(what == LINE);
                self.state[e] = what;
                edge.dots.iter().for_each(|&d| self.dots[d] = (self.dots[d].0 + on, self.dots[d].1 - 1));
                edge.faces.iter().for_each(|&f| self.faces[f] = (self.faces[f].0 + on, self.faces[f].1 - 1));
                if self.found < 2 && self.fits(e) {
                    self.go(rest);
                }
                edge.dots.iter().for_each(|&d| self.dots[d] = (self.dots[d].0 - on, self.dots[d].1 + 1));
                edge.faces.iter().for_each(|&f| self.faces[f] = (self.faces[f].0 - on, self.faces[f].1 + 1));
            }
        }
    }
    let grid = &p.grid;
    // Face by face, so that numbers and dots are settled soon.
    let mut order: Vec<usize> = Vec::new();
    for face in &grid.faces {
        for &e in &face.edges {
            if !order.contains(&e) {
                order.push(e);
            }
        }
    }
    let mut faces: Vec<(usize, usize)> = grid.faces.iter().map(|f| (0, f.edges.len())).collect();
    faces.push((0, grid.edges.len()));
    let dots = grid.dots.iter().map(|d| (0, d.edges.len())).collect();
    let mut search = Search { p, state: vec![OPEN; grid.edges.len()], dots, faces, found: 0 };
    search.go(&order);
    search.found
}

#[test]
fn puzzles_have_one_solution_and_logic_finds_it() {
    each_kind(|kind| {
        for (i, shape) in shapes(kind).into_iter().take(12).enumerate() {
            for level in LEVELS {
                let p = generate(shape, level, &mut Rng::new(i as u64)).unwrap();
                let solver = Solver::new(&p.grid);
                assert_eq!(p.level, level, "{shape:?}");
                assert!(solver.finished(&p.clues, &p.solution), "{shape:?} {level:?}");
                let mut state = vec![OPEN; p.solution.len()];
                assert!(solver.solve(&p.clues, &mut state, level), "{shape:?} {level:?}");
                let lines = |s: &[u8]| s.iter().map(|&x| x == LINE).collect::<Vec<bool>>();
                assert_eq!(lines(&state), lines(&p.solution), "{shape:?} {level:?}");
                // No easier level gets there.
                for &easier in LEVELS.iter().filter(|&&l| l < level) {
                    assert!(!solver.solve(&p.clues, &mut vec![OPEN; state.len()], easier), "{shape:?} {level:?}");
                }
            }
        }
    });
}

#[test]
fn brute_force_agrees_on_small_boards() {
    each_kind(|kind| {
        for seed in 0..6 {
            // Smaller than the game offers, for the sake of time.
            let side = 55 + 5 * (kind as u16 % 2);
            let shape = Shape { kind, w: side, h: side, patch: if kind.aperiodic() { seed } else { 0 } };
            let shape = if Grid::new(shape).is_some_and(|g| g.faces.len() > 6) { shape } else { Shape::sized(kind, 0, true, seed) };
            let level = LEVELS[seed as usize % 3];
            let p = generate(shape, level, &mut Rng::new(seed as u64)).unwrap();
            assert_eq!(count_solutions(&p), 1, "{shape:?} {level:?} seed {seed}");
        }
    });
}

/// Every hint has to agree with the one true solution, from wherever the player has got to,
/// and say what it follows from.
#[test]
fn hints_are_sound_and_finish_the_puzzle() {
    let seen: [std::sync::atomic::AtomicUsize; 7] = Default::default();
    each_kind(|kind| {
        for seed in 0..6u64 {
            let level = LEVELS[seed as usize % 3];
            let shape = Shape::sized(kind, seed as usize / 3, seed % 2 == 0, seed as u16);
            let mut game = Game::new(shape, level, seed).unwrap();
            let solution = game.puzzle().solution.clone();
            let mut rng = Rng::new(seed);
            for _ in 0..rng.below(solution.len() / 2) {
                let e = rng.below(solution.len());
                game.fill(&[e], solution[e]);
            }
            while !game.solved() {
                let step = game.hint().expect("there's always a next step");
                assert!(!step.edges.is_empty());
                for &(e, what) in &step.edges {
                    assert_eq!(game.board()[e], OPEN, "{shape:?} {step:?}");
                    assert_eq!(what, solution[e], "{shape:?} {step:?}");
                }
                match step.reason {
                    Reason::Number | Reason::Cell => assert_eq!(step.faces.len(), 1),
                    Reason::Dot => assert!(step.dot.is_some()),
                    Reason::Loop => {}
                    Reason::Pair | Reason::Side => assert!(step.faces.len() > 1, "{step:?}"),
                    Reason::Chain => {}
                }
                if step.reason != Reason::Side {
                    assert!(step.faces.iter().all(|&f| game.puzzle().clues[f].is_some()), "{step:?}");
                }
                seen[step.reason as usize].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                for what in [LINE, NONE] {
                    let edges: Vec<usize> = step.edges.iter().filter(|s| s.1 == what).map(|s| s.0).collect();
                    game.fill(&edges, what);
                }
            }
            assert!(game.hint().is_none() && game.mistakes().is_empty());
            assert_eq!(game.clashes(), Default::default());
        }
    });
    let seen = seen.map(|s| s.into_inner());
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

fn small() -> Game {
    Game::new(Shape::sized(Kind::Squares, 0, true, 0), Level::Easy, 5).unwrap()
}

#[test]
fn undo_redo_and_quick_taps() {
    let mut game = small();
    assert!(!game.can_undo() && !game.fill(&[0], OPEN));
    assert!(game.fill(&[3], LINE));
    assert!(game.refill(&[3], NONE)); // the second tap on the same edge
    assert_eq!(game.board()[3], NONE);
    assert_eq!(game.undo(), [3]);
    assert!(!game.can_undo() && game.can_redo());
    assert_eq!(game.redo(), [3]);
    assert_eq!(game.board()[3], NONE);
    // Another edge changed last, so this is a move of its own.
    assert!(game.fill(&[4], LINE) && game.refill(&[3], LINE));
    assert_eq!(game.undo(), [3]);
    assert_eq!((game.board()[3], game.board()[4]), (NONE, LINE));
    assert!(game.restart());
    assert!(game.board().iter().all(|&b| b == OPEN));
    game.undo();
    assert_eq!(game.board()[4], LINE);
}

#[test]
fn broken_rules_are_found() {
    let mut game = small();
    assert_eq!(game.clashes(), Default::default());
    let clue = |game: &Game, f: usize| game.puzzle().clues[f];
    let f = (0..49).find(|&f| clue(&game, f).is_some_and(|c| c < 3)).unwrap();
    let edges = game.grid().faces[f].edges.clone();
    // All four sides: a closed loop, and too many lines for the number.
    game.fill(&edges, LINE);
    let clashes = game.clashes();
    assert!(clashes.faces.contains(&f));
    let mut closed = edges.clone();
    closed.sort_unstable();
    assert_eq!(clashes.edges, closed);
    assert!(clashes.dots.is_empty());
    // One side gone, and it's not closed any more.
    game.fill(&edges[..1], OPEN);
    assert!(game.clashes().edges.is_empty());
    // A dead end.
    game.restart();
    let dot = game.grid().dots[0].edges.clone();
    game.fill(&dot[1..], NONE);
    game.fill(&dot[..1], LINE);
    assert_eq!(game.clashes().dots, [0]);
    // A branch.
    game.restart();
    let d = game.grid().dots.iter().position(|d| d.edges.len() == 4).unwrap();
    let dot = game.grid().dots[d].edges.clone();
    game.fill(&dot[1..], LINE);
    assert_eq!(game.clashes().dots, [d]);
}

#[test]
fn checking_finds_and_clears_mistakes() {
    let mut game = small();
    let solution = game.puzzle().solution.clone();
    let (on, off) = (solution.iter().position(|&s| s == LINE).unwrap(), solution.iter().position(|&s| s == NONE).unwrap());
    game.fill(&[on, off], LINE);
    assert_eq!(game.mistakes(), [off]);
    assert!(game.hint().is_none());
    assert!(game.clear_mistakes());
    assert!(game.mistakes().is_empty() && game.board()[on] == LINE);
    // Solved once the loop is drawn, whatever's been ruled out. Then nothing changes.
    let lines: Vec<usize> = (0..solution.len()).filter(|&e| solution[e] == LINE).collect();
    game.fill(&lines, LINE);
    assert!(game.solved() && !game.fill(&[off], NONE) && !game.refill(&[off], NONE));
}

#[test]
fn saves_come_back_the_same() {
    each_kind(|kind| {
        for patch in 0..3 {
            let mut game = Game::new(Shape::sized(kind, patch as usize, true, patch * 9), Level::Medium, 3).unwrap();
            let hint = game.hint().unwrap();
            game.fill(&[hint.edges[0].0], hint.edges[0].1);
            game.fill(&[1, 2], NONE);
            game.undo();
            let data = game.save();
            let back = Game::load(&data).unwrap();
            assert_eq!(back.save(), data);
            assert_eq!(back.board(), game.board());
            assert_eq!(back.puzzle().clues, game.puzzle().clues);
            assert_eq!(back.puzzle().level, game.puzzle().level);
            assert!(back.can_undo() && back.can_redo());
        }
    });
}

#[test]
fn damaged_saves_are_refused() {
    let mut game = small();
    game.fill(&[1], LINE);
    let data = game.save();
    assert!(Game::load(&[]).is_none());
    for n in 0..data.len() {
        assert!(Game::load(&data[..n]).is_none(), "cut to {n}");
    }
    // Changing any byte is refused, or gives a game that still works.
    for i in 0..data.len() {
        for change in [1, 0x55, 0xff] {
            let mut bad = data.clone();
            bad[i] ^= change;
            if let Some(mut game) = Game::load(&bad) {
                game.hint();
                game.clashes();
                game.undo();
            }
        }
    }
}
