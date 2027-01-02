use dally_galaxies::{generate, Game, Grid, Level, Marked, Reason, Solver, LEVELS, NONE};
use dally_rng::Rng;
use std::sync::LazyLock;

const SIZES: [(usize, usize); 3] = [(7, 7), (8, 11), (10, 14)];

/// Every way to fill the board, up to `most`, going only by the rules: each square and its
/// opposite have the same dot, and each galaxy is in one piece.
fn count(grid: &Grid, owner: &[u8], most: usize) -> usize {
    let reach: Vec<_> = (0..grid.dots.len()).map(|i| grid.flood(&grid.home[i], |c| grid.fits(owner, c, i), |_| false)).collect();
    let could = |c: usize| (0..grid.dots.len()).filter(|&i| reach[i].contains(c)).collect::<Vec<_>>();
    if (0..owner.len()).any(|c| owner[c] != NONE && !could(c).contains(&(owner[c] as usize))) {
        return 0;
    }
    let open = (0..owner.len()).filter(|&c| owner[c] == NONE).min_by_key(|&c| could(c).len());
    let Some(c) = open else { return 1 };
    let mut found = 0;
    for i in could(c) {
        let mut next = owner.to_vec();
        next[c] = i as u8;
        next[grid.opposite(c, i).unwrap()] = i as u8;
        found += count(grid, &next, most - found);
        if found >= most {
            break;
        }
    }
    found
}

/// The boards that most of the tests use, made once. Each comes with its seed.
static BOARDS: LazyLock<Vec<(u64, u64, Game)>> = LazyLock::new(|| {
    // Fewer of the big ones, which take the longest.
    let seeds = |w: usize| if w == 7 { 16 } else { 4 };
    let kinds = SIZES.into_iter().flat_map(|size| LEVELS.map(|level| (size, level)));
    let each = kinds.flat_map(|((w, h), level)| (0..seeds(w)).map(move |seed| (w, h, level, seed)));
    std::thread::scope(|scope| {
        let jobs: Vec<_> = each.map(|(w, h, level, seed)| scope.spawn(move || (16 / seeds(w), seed, Game::new(w, h, level, seed).unwrap()))).collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    })
});

/// This many small boards of each level, up to 16, and a quarter as many of each bigger size.
fn boards(n: u64) -> impl Iterator<Item = (Game, Rng)> {
    BOARDS.iter().filter(move |(share, seed, _)| seed * share < n).map(|(_, seed, game)| (game.clone(), Rng::new(seed + 1000)))
}

/// The edges between two galaxies.
fn borders(game: &Game) -> Vec<usize> {
    let right = &game.puzzle().solution;
    (0..game.grid().edges.len()).filter(|&e| right[game.grid().edges[e][0]] != right[game.grid().edges[e][1]]).collect()
}

fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    (1..items.len()).rev().for_each(|k| items.swap(k, rng.below(k + 1)));
}

/// A board from a picture, with a letter for each galaxy and its dot in the middle.
fn picture(rows: &[&str]) -> Game {
    let (w, h) = (rows[0].len(), rows.len());
    let squares: Vec<u8> = rows.iter().flat_map(|r| r.bytes()).collect();
    let mut names: Vec<u8> = squares.clone();
    names.sort_unstable();
    names.dedup();
    let middle = |name: &u8| {
        let has: Vec<usize> = (0..w * h).filter(|&c| squares[c] == *name).collect();
        let sum = |f: &dyn Fn(usize) -> usize| has.iter().map(|&c| 2 * f(c) + 1).sum::<usize>() / has.len();
        [sum(&|c| c % w) as u8, sum(&|c| c / w) as u8]
    };
    let dots: Vec<u8> = names.iter().flat_map(middle).collect();
    let grid = Grid::new(w, h, dots.chunks(2).map(|d| (d[0] as usize, d[1] as usize)).collect()).unwrap();
    let mut data = vec![2, w as u8, h as u8, names.len() as u8];
    data.extend(dots);
    data.extend(vec![NONE; w * h]);
    data.extend(vec![0; grid.edges.len().div_ceil(8) + 2 + 8]);
    Game::load(&data).expect("it has one solution")
}

#[test]
fn small_puzzles_have_one_solution() {
    for level in LEVELS {
        for seed in 0..60 {
            let p = generate(7, 7, level, &mut Rng::new(seed)).unwrap();
            assert_eq!(count(&p.grid, &p.grid.start(), 2), 1, "{level:?} {seed}");
        }
    }
}

#[test]
fn big_puzzles_have_one_solution() {
    for (game, _) in boards(16) {
        assert_eq!(count(game.grid(), &game.grid().start(), 2), 1);
    }
}

#[test]
fn boards_can_be_wide_or_tall() {
    for (w, h) in [(11, 8), (14, 10), (5, 14)] {
        let p = generate(w, h, Level::Medium, &mut Rng::new(3)).unwrap();
        assert_eq!((p.grid.w, p.grid.h, count(&p.grid, &p.grid.start(), 2)), (w, h, 1));
    }
}

#[test]
fn solutions_follow_the_rules() {
    for (game, _) in boards(12) {
        let (grid, right) = (game.grid(), &game.puzzle().solution);
        for i in 0..grid.dots.len() {
            let has = |c: usize| right[c] as usize == i;
            let joined = grid.flood(&grid.home[i], has, |_| false);
            for c in (0..grid.squares()).filter(|&c| has(c)) {
                assert!(joined.contains(c));
                assert!(has(grid.opposite(c, i).unwrap()));
            }
        }
    }
}

#[test]
fn a_level_is_the_hardest_step_it_takes() {
    for (game, _) in boards(12) {
        let level = game.puzzle().level;
        for easier in LEVELS.into_iter().filter(|&l| l < level) {
            assert_eq!(Solver::new(game.grid()).solve(easier), None);
        }
        assert_eq!(Solver::new(game.grid()).solve(level), Some((level, game.puzzle().solution.clone())));
    }
}

#[test]
fn sizes_out_of_range_are_refused() {
    for (w, h) in [(4, 7), (7, 4), (15, 7), (7, 15), (0, 0)] {
        assert!(Game::new(w, h, Level::Easy, 1).is_none());
    }
    assert!(Grid::new(7, 7, vec![(3, 3), (4, 4)]).is_none(), "both touch the same square");
    assert!(Grid::new(7, 7, vec![(0, 3)]).is_none());
    assert!(Grid::new(7, 7, vec![(14, 3)]).is_none());
}

/// Hints alone finish the board from anywhere that's right, and each only says what's true.
#[test]
fn hints_finish_from_anywhere() {
    for (k, (mut game, mut rng)) in boards(16).enumerate() {
        game.set_auto(k % 2 == 1);
        let right = game.puzzle().solution.clone();
        let mut lines = borders(&game);
        shuffle(&mut lines, &mut rng);
        lines.truncate(rng.below(lines.len()));
        game.draw(&lines, true, false);
        for _ in 0..rng.below(right.len()) {
            let c = rng.below(right.len());
            game.claim(right[c] as usize, &[c], false);
        }
        while let Some(step) = game.hint() {
            assert_eq!(right[step.square] as usize, step.dot);
            assert_eq!(game.board().owner[step.square], NONE);
            assert!(step.because.is_empty() == (step.reason.level() < Level::Hard));
            assert!(game.claim(step.dot, &[step.square], false));
            assert_eq!(game.clashes(), Marked::default());
        }
        assert!(game.solved());
    }
}

/// What a hint says about the other dots is so, worked out again from the rules.
#[test]
fn hints_say_why() {
    let mut seen = [0; 5];
    for (mut game, _) in boards(16) {
        while let Some(step) = game.hint() {
            seen[step.reason as usize] += 1;
            let (grid, owner) = (game.grid(), game.owners());
            let others: Vec<usize> = game.fits(step.square).into_iter().filter(|&i| i != step.dot).collect();
            let reach = |i: usize, owner: &[u8], but: usize| grid.flood(&grid.home[i], |c| c != but && grid.opposite(but, i) != Some(c) && grid.fits(owner, c, i), |_| false);
            match step.reason {
                Reason::Opposite => assert!(others.is_empty()),
                Reason::Beside => {
                    assert!(!others.is_empty());
                    assert!(others.iter().all(|&i| grid.around[step.square].iter().all(|&(_, n)| !grid.fits(&owner, n, i))));
                }
                Reason::Reach => assert!(others.iter().all(|&i| !grid.flood(&grid.home[i], |c| grid.fits(&owner, c, i), |_| false).contains(step.square))),
                Reason::Path => {
                    assert_eq!(owner[step.because[0]] as usize, step.dot);
                    assert!(!reach(step.dot, &owner, step.square).contains(step.because[0]));
                }
                Reason::Chain => {
                    for i in others {
                        let mut next = owner.clone();
                        next[step.square] = i as u8;
                        next[grid.opposite(step.square, i).unwrap()] = i as u8;
                        assert_eq!(count(grid, &next, 1), 0);
                    }
                }
            }
            game.claim(step.dot, &[step.square], false);
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

#[test]
fn drawing_every_line_solves_it() {
    for (mut game, mut rng) in boards(8) {
        assert!(!game.lines().contains(&true), "it starts bare");
        let auto = rng.below(2) == 1;
        game.set_auto(auto);
        let mut lines = borders(&game);
        shuffle(&mut lines, &mut rng);
        for e in lines {
            // Between dots side by side, the last ones can draw themselves.
            assert!(game.draw(&[e], true, false) || auto && game.solved());
            assert_eq!(game.clashes(), Marked::default());
        }
        assert!(game.solved());
        assert_eq!(game.owners(), game.puzzle().solution);
    }
}

#[test]
fn claiming_every_square_solves_it() {
    for (mut game, mut rng) in boards(8) {
        let right = game.puzzle().solution.clone();
        let mut squares: Vec<usize> = (0..right.len()).collect();
        shuffle(&mut squares, &mut rng);
        let auto = rng.below(2) == 1;
        game.set_auto(auto);
        for c in squares {
            assert!(auto || game.solved() || !game.lines().contains(&true), "none until it's done");
            game.claim(right[c] as usize, &[c], false);
            assert_eq!(game.clashes(), Marked::default());
            let owner = &game.board().owner;
            assert!((0..owner.len()).all(|c| owner[c] == NONE || owner[game.grid().opposite(c, owner[c] as usize).unwrap()] == owner[c]));
        }
        assert!(game.solved());
        assert!(!game.claim(0, &[0], false) && !game.clear(&[0], false) && !game.draw(&[0], true, false), "nothing changes after that");
        assert!(game.undo() && !game.solved());
    }
}

const ROWS: [&str; 5] = ["aaabb", "ccccc", "ddeee", "ddeee", "ddeee"];

#[test]
fn a_claim_takes_the_opposite_too() {
    let mut game = picture(&ROWS);
    // The dot of a is in the middle of its three, and b's is between its two.
    let (a, b) = (0, 1);
    let line = edge_of(&game, 2, 3);
    assert_eq!(game.owners()[..5], [NONE, a, NONE, b, b]);
    assert_eq!(game.board().owner[..5], [NONE; 5], "nothing shows until it's claimed");
    assert!(game.claim(a as usize, &[1], false), "its own can be claimed alone");
    assert_eq!(game.board().owner[..5], [NONE, a, NONE, NONE, NONE]);
    assert!(!game.claim(a as usize, &[1], false));
    assert!(game.claim(a as usize, &[0], false));
    assert_eq!(game.board().owner[..5], [a, a, a, NONE, NONE]);
    // The line between them only comes with it if that's wanted.
    assert!(!game.lines().contains(&true));
    game.set_auto(true);
    assert!(game.lines()[line]);
    assert!(!game.draw(&[line], false, false) && !game.draw(&[edge_of(&game, 0, 1)], true, false), "it's settled");
    assert!(game.clear(&[2], false));
    assert_eq!(game.board().owner[..5], [NONE, a, NONE, NONE, NONE]);
    assert!(!game.lines()[line]);
    assert!(game.clear(&[1], false) && !game.clear(&[1], false));
    assert!(!game.draw(&[edge_of(&game, 3, 4)], true, false), "b's dot is there");
    assert!(!game.claim(b as usize, &[2], false), "its opposite is off the board");
}

#[test]
fn a_drag_is_one_move() {
    let mut game = picture(&ROWS);
    let e = 4;
    let has = |game: &Game| game.owners().iter().filter(|&&i| i as usize == e).count();
    game.draw(&[edge_of(&game, 13, 18)], true, false);
    let before = game.board().clone();
    assert!(game.claim(e, &[12], false));
    assert!(game.claim(e, &[12, 13], true));
    assert!(game.claim(e, &[12, 13, 14], true));
    assert_eq!(has(&game), 7);
    // Backing up takes squares back, and going all the way leaves things as they were.
    assert!(game.claim(e, &[12], true));
    assert_eq!(has(&game), 3);
    assert!(!game.claim(e, &[], true));
    assert_eq!(*game.board(), before);
    assert!(game.claim(e, &[12, 13, 14], false));
    assert!(game.undo() && !game.lines().iter().all(|&l| !l), "the line is a move of its own");
    assert_eq!(*game.board(), before);
    assert!(game.redo() && !game.can_redo());
    assert_eq!(has(&game), 7);
}

#[test]
fn notes_come_in_pairs_and_go_when_claimed() {
    let mut game = picture(&ROWS);
    let (a, c, d, e) = (0, 2, 3, 4);
    // The middle of the left side could be d's. Its opposite gets the note too.
    assert!(game.note(10, d));
    let noted = game.notes();
    let o = game.grid().opposite(10, d).unwrap();
    assert_eq!(noted, vec![(10, d), (o, d)]);
    assert!(game.note(o, d), "taking it off either takes both");
    assert_eq!(game.notes(), vec![]);
    assert!(!game.note(20, a), "its opposite is off the board");
    // Claiming a square erases its notes, and the rest are left alone.
    assert!(game.note(5, c) && game.note(10, d));
    let before = game.notes();
    let own = game.grid().home[d].clone();
    assert!(game.claim(d, &[10], false));
    assert!(own.iter().all(|&c| game.board().owner[c] == NONE), "only what was asked for");
    assert!(!game.notes().is_empty());
    assert!(game.notes().iter().all(|&(c, i)| before.contains(&(c, i)) && c != 10 && c != o));
    let left = game.notes();
    assert!(game.clear(&[10], false));
    assert_eq!(game.notes(), left, "they don't come back with the square");
    assert!(game.undo() && game.undo());
    assert_eq!(game.notes(), before, "but undo brings them back");
    // So does backing up in the middle of a drag.
    assert!(game.claim(d, &[10], false) && !game.claim(d, &[], true));
    assert_eq!(game.notes(), before);
    // One for another dot goes from its opposite too, even though that isn't claimed.
    assert!(game.note(12, c) && game.notes().contains(&(2, c)));
    assert!(game.claim(e, &[12], false) && game.board().owner[2] == NONE);
    assert_eq!(game.notes(), before);
    assert!(Game::load(&game.save()).is_some_and(|g| g.notes() == game.notes()));
    assert!(game.undo() && game.undo());
    assert_eq!(game.notes(), before);
    // They can move, or be dropped where they can't go.
    assert!(game.move_note(10, 11, d));
    assert!(game.notes().contains(&(11, d)) && !game.notes().contains(&(10, d)) && !game.notes().contains(&(o, d)));
    assert!(game.undo());
    assert!(game.move_note(10, 0, d) && !game.notes().iter().any(|&(_, i)| i == d));
    assert!(!game.move_note(10, 11, d), "it's gone");
    assert!(game.undo());
    assert_eq!(game.notes(), before);
    // A square that a dot touches takes that dot's, until it's claimed.
    let home = game.grid().home[d][0];
    assert!(game.note(home, d) && !game.note(home, c) && game.notes().contains(&(home, d)));
    assert!(game.claim(d, &[home], false) && !game.notes().contains(&(home, d)));
    assert!(game.undo() && game.undo());
    assert!(game.clear_notes(10, false) && !game.clear_notes(10, false));
    assert!(game.notes().iter().all(|&(s, i)| i == c && s != 10));
    assert!(!game.notes().is_empty());
}

#[test]
fn broken_rules_are_marked() {
    let mut game = picture(&ROWS);
    let [corner, under, right] = [[0, 1], [0, 5], [5, 6]].map(|[a, b]| edge_of(&game, a, b));
    // A corner closed off with no dot in it.
    game.draw(&[corner, under], true, false);
    assert_eq!(game.clashes(), Marked { squares: vec![0], edges: vec![] });
    assert_eq!(game.mistakes(), Marked { squares: vec![], edges: vec![corner] });
    assert_eq!(game.hint(), None);
    assert!(game.clear_mistakes());
    assert_eq!(game.clashes(), Marked::default());
    // A square cut off from a galaxy that was finished.
    let row: Vec<usize> = (0..5).flat_map(|x| [edge_of(&game, x, x + 5), edge_of(&game, x + 5, x + 10)]).collect();
    game.draw(&row, true, false);
    assert!(game.finished()[2]);
    game.draw(&[right], true, false);
    assert_eq!(game.clashes(), Marked { squares: vec![5, 9], edges: vec![] }, "one is cut off, and so its opposite is without it");
    game.undo();
    assert_eq!(game.clashes(), Marked::default());
    // One dot, and not symmetrical: e with one of its own missing.
    let mut game = picture(&ROWS);
    game.draw(&borders(&game), true, false);
    assert!(game.solved());
    game.undo();
    let mut lines = borders(&game);
    lines.extend([edge_of(&game, 23, 24), edge_of(&game, 19, 24)]);
    game.draw(&lines, true, false);
    assert_eq!(game.clashes().squares, vec![12, 24]);
}

fn edge_of(game: &Game, a: usize, b: usize) -> usize {
    game.grid().edges.iter().position(|e| *e == [a, b]).unwrap()
}

/// A dot on a corner takes one pair of its squares at a time.
#[test]
fn a_corner_fills_one_way_at_a_time() {
    let corner = |game: &Game| game.grid().home.iter().position(|home| home.len() == 4);
    let (mut game, i) = boards(16).find_map(|(game, _)| corner(&game).map(|i| (game, i))).expect("some have one");
    let own = game.grid().home[i].clone();
    assert!(game.claim(i, &own[..1], false));
    let has: Vec<usize> = (0..game.grid().squares()).filter(|&c| game.board().owner[c] != NONE).collect();
    assert_eq!(has, [own[0], game.grid().opposite(own[0], i).unwrap()]);
}

/// Whatever is beside a claimed square is opposite it too.
#[test]
fn walls_follow_from_what_is_opposite() {
    let mut game = picture(&ROWS);
    let e = 4;
    game.set_auto(true);
    // The bottom right of e is in the corner of the board, so there are lines around its top left.
    assert!(game.claim(e, &[12], false));
    assert!(game.lines()[edge_of(&game, 7, 12)] && game.lines()[edge_of(&game, 11, 12)]);
    assert!(!game.lines()[edge_of(&game, 12, 13)] && !game.lines()[edge_of(&game, 12, 17)]);
    assert!(game.settled()[edge_of(&game, 7, 12)] && !game.settled()[edge_of(&game, 12, 13)]);
    // One that's drawn has one opposite, and either takes away both.
    let (drawn, across) = (edge_of(&game, 12, 13), edge_of(&game, 23, 24));
    for off in [drawn, across] {
        assert!(game.draw(&[drawn], true, false));
        assert!(game.lines()[across]);
        assert!(game.draw(&[off], false, false));
        assert!(!game.lines()[drawn] && !game.lines()[across]);
    }
    // While everything claimed is right, so is every line.
    for (mut game, mut rng) in boards(16) {
        game.set_auto(true);
        let (right, lines) = (game.puzzle().solution.clone(), borders(&game));
        for _ in 0..right.len() / 2 {
            let c = rng.below(right.len());
            game.claim(right[c] as usize, &[c], false);
            game.draw(&[lines[rng.below(lines.len())]], true, false);
            assert!(game.lines().iter().enumerate().all(|(e, &on)| !on || lines.contains(&e)));
            assert_eq!(game.clashes(), Marked::default());
        }
    }
}

#[test]
fn a_stray_line_is_marked() {
    let mut game = picture(&ROWS);
    let mut lines = borders(&game);
    let stray = edge_of(&game, 12, 13);
    lines.push(stray);
    game.draw(&lines, true, false);
    assert_eq!(game.clashes(), Marked { squares: vec![], edges: vec![stray] });
    assert!(!game.solved());
    game.draw(&[stray], false, false);
    assert!(game.solved());
}

/// Every dot can have a whole galaxy while there are squares left over that aren't in any.
#[test]
fn leftover_squares_are_not_solved() {
    for auto in [false, true] {
        // The ends are cut off from a, but its dot still has the square that it's in.
        let mut game = picture(&ROWS);
        game.set_auto(auto);
        let mut lines = borders(&game);
        lines.extend([edge_of(&game, 0, 1), edge_of(&game, 1, 2)]);
        game.draw(&lines, true, false);
        assert!(game.finished().iter().all(|&f| f));
        assert_eq!(game.clashes().squares, vec![0, 2]);
        assert!(!game.solved());
        assert!(game.clear_mistakes() && game.solved());
    }
}

/// Every square can be claimed, with its opposite, while some aren't joined to their dot.
#[test]
fn claims_apart_from_their_dot_are_not_solved() {
    let mut found = 0;
    for (game, _) in boards(16) {
        let (grid, right) = (game.grid(), &game.puzzle().solution);
        for (i, c) in (0..grid.dots.len()).flat_map(|i| (0..right.len()).map(move |c| (i, c))) {
            // Give a square to the wrong dot, and whatever has to go with it so that every galaxy
            // is still symmetrical.
            let mut owner = right.clone();
            let mut queue = vec![c];
            let fits = loop {
                let Some(c) = queue.pop() else { break true };
                if owner[c] as usize == i {
                    continue;
                }
                let Some(o) = grid.opposite(c, i).filter(|_| grid.start()[c] == NONE) else { break false };
                queue.extend([o, grid.opposite(c, right[c] as usize).unwrap()]);
                owner[c] = i as u8;
            };
            let joined = |c: usize| grid.flood(&grid.home[owner[c] as usize], |n| owner[n] == owner[c], |_| false).contains(c);
            let apart: Vec<usize> = (0..owner.len()).filter(|&c| !joined(c)).collect();
            if !fits || apart.is_empty() {
                continue;
            }
            found += 1;
            let mut game = game.clone();
            (0..owner.len()).for_each(|c| _ = game.claim(owner[c] as usize, &[c], false));
            assert_eq!(game.board().owner, owner);
            assert_eq!(game.clashes().squares, apart);
            assert!(!game.solved());
            game.set_auto(true);
            assert!(!game.solved());
        }
    }
    assert!(found > 0);
}

/// Moves of every kind at random, right or wrong.
fn mess(game: &mut Game, rng: &mut Rng, moves: usize) {
    game.set_auto(rng.below(2) == 1);
    let (squares, edges) = (game.grid().squares(), game.grid().edges.len());
    for _ in 0..moves {
        let c = rng.below(squares);
        let fits = game.fits(c);
        match rng.below(6) {
            0 | 1 if !fits.is_empty() => _ = game.claim(fits[rng.below(fits.len())], &[c], rng.below(3) == 0),
            2 if !fits.is_empty() => _ = game.note(c, fits[rng.below(fits.len())]),
            3 if rng.below(4) == 0 => _ = game.clear_notes(c, false),
            3 if rng.below(4) == 0 && !game.notes().is_empty() => {
                let (from, dot) = game.notes()[rng.below(game.notes().len())];
                game.move_note(from, c, dot);
            }
            3 => _ = game.clear(&[c], false),
            4 => _ = game.draw(&[rng.below(edges), rng.below(edges)], rng.below(4) > 0, false),
            _ if rng.below(3) == 0 => _ = game.undo(),
            _ => {}
        }
    }
}

#[test]
fn saves_come_back_the_same() {
    for (mut game, mut rng) in boards(8) {
        mess(&mut game, &mut rng, 80);
        let data = game.save();
        let mut back = Game::load(&data).expect("it was just saved");
        assert_eq!(back.save(), data);
        assert_eq!(back.puzzle(), game.puzzle());
        while game.undo() {
            assert!(back.undo());
            assert_eq!(back.board(), game.board());
        }
        assert!(!back.undo());
        assert_eq!(game.owners(), game.grid().start());
        assert_eq!(game.notes(), vec![]);
    }
}

#[test]
fn damaged_saves_are_refused() {
    let (mut game, mut rng) = boards(1).next().unwrap();
    mess(&mut game, &mut rng, 30);
    let data = game.save();
    for n in 0..data.len() {
        assert!(Game::load(&data[..n]).is_none());
    }
    assert!(Game::load(&[&data[..], &[0]].concat()).is_none());
    // Whatever else is in there, it either makes sense or it's refused.
    for _ in 0..3000 {
        let mut bad = data.clone();
        let at = rng.below(bad.len());
        bad[at] = rng.below(256) as u8;
        if let Some(mut game) = Game::load(&bad) {
            mess(&mut game, &mut rng, 5);
            game.clashes();
            game.hint();
        }
    }
}

#[test]
fn clearing_mistakes_leaves_what_is_right() {
    for (mut game, mut rng) in boards(8) {
        mess(&mut game, &mut rng, 60);
        let (before, wrong) = (game.board().clone(), game.mistakes());
        let had = game.clear_mistakes();
        assert_eq!(had, wrong != Marked::default());
        assert_eq!(game.mistakes(), Marked::default());
        let right = &game.puzzle().solution;
        assert!((0..right.len()).all(|c| before.owner[c] != right[c] || game.board().owner[c] == right[c]));
        assert!(game.solved() || game.hint().is_some());
        if had {
            game.undo();
            assert_eq!(*game.board(), before, "one move");
        }
    }
}

#[test]
fn starting_over_can_be_undone() {
    let (mut game, mut rng) = boards(1).next().unwrap();
    assert!(!game.restart());
    mess(&mut game, &mut rng, 30);
    let before = game.board().clone();
    assert!(game.restart());
    assert_eq!(game.owners(), game.grid().start());
    assert!(game.undo());
    assert_eq!(*game.board(), before);
}
