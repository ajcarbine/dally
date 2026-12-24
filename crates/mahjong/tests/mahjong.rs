use dally_mahjong::deal::{kind, KINDS};
use dally_mahjong::solver::{solve, Outcome};
use dally_mahjong::{shapes, Game, Level, Pair, Shape, Spot, Stack, Tiles};
use dally_rng::Rng;

/// Every shape at every level it can have.
fn boards() -> impl Iterator<Item = (&'static Shape, Level)> {
    shapes().iter().flat_map(|s| Level::ALL.into_iter().filter(|&l| l >= Level::lowest(s.spots.len())).map(move |l| (s, l)))
}

fn play_randomly(game: &mut Game, rng: &mut Rng) {
    while let moves @ [_, ..] = &game.moves()[..] {
        let [a, b] = moves[rng.below(moves.len())].tiles();
        assert!(game.play(a, b));
    }
}

fn width(shape: &Shape) -> u8 {
    shape.spots.iter().map(|s| s.x + 2).max().unwrap()
}

#[test]
fn shapes_are_sound() {
    for (n, shape) in shapes().iter().enumerate() {
        let name = &shape.name;
        assert!(shapes()[..n].iter().all(|s| s.name != *name), "two named {name}");
        assert!(shape.spots.len() % 2 == 0 && (2..=144).contains(&shape.spots.len()), "{name}: {} tiles", shape.spots.len());
        for (i, &s) in shape.spots.iter().enumerate() {
            assert!(!shape.spots[..i].iter().any(|&t| t.z == s.z && s.overlaps(t)), "{name}: {s:?} overlaps another");
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let quarter = |t: &Spot| t.z + 1 == s.z && (t.x..t.x + 2).contains(&(s.x + x)) && (t.y..t.y + 2).contains(&(s.y + y));
                assert!(s.z == 0 || shape.spots.iter().any(quarter), "{name}: {s:?} hangs over");
            }
        }
        assert_eq!(shape.spots.iter().map(|s| s.x).min(), Some(0), "{name}");
        assert_eq!(shape.spots.iter().map(|s| s.y).min(), Some(0), "{name}");
    }
}

#[test]
fn there_are_shapes_for_phones_and_for_larger_screens() {
    let tall = shapes().iter().filter(|s| width(s) <= 18).count();
    assert!(tall >= 3 && shapes().len() - tall >= 3);
}

#[test]
fn levels_say_how_many_tiles_share_a_face() {
    for (shape, level) in boards() {
        for seed in 0..20 {
            let game = Game::new(shape, level, seed);
            assert_eq!(game.level(), level);
            let mut counts = [0; KINDS];
            game.faces().iter().for_each(|&f| counts[kind(f)] += 1);
            assert!(counts.iter().all(|c| [0, 2, 4].contains(c)));
            let [twos, fours] = [2, 4].map(|n| counts.iter().filter(|&&c| c == n).count());
            match level {
                Level::Easy => assert_eq!(fours, 0),
                Level::Medium => assert!(fours > 0 && twos > 0),
                Level::Hard => assert!(twos <= 1),
            }
        }
    }
    let turtle = shapes().iter().find(|s| s.spots.len() == 144).unwrap();
    assert_eq!(Game::new(turtle, Level::Easy, 1).level(), Level::Hard, "too many tiles for less");
}

#[test]
fn every_board_clears_by_following_hints() {
    for (shape, level) in boards() {
        for seed in 0..40 {
            let mut game = Game::new(shape, level, seed);
            while !game.won() {
                let [a, b] = game.hint().expect("a way to clear it").tiles();
                assert!(game.play(a, b), "{} {level:?} {seed}", shape.name);
            }
            assert!(!game.stuck() && game.hint().is_none());
        }
    }
}

#[test]
fn easy_never_gets_stuck() {
    let mut rng = Rng::new(7);
    for (shape, _) in boards().filter(|&(_, l)| l == Level::Easy) {
        for seed in 0..200 {
            let mut game = Game::new(shape, Level::Easy, seed);
            play_randomly(&mut game, &mut rng);
            assert!(game.won(), "{} {seed}", shape.name);
        }
    }
}

#[test]
fn going_back_finds_the_latest_point_that_clears() {
    let mut rng = Rng::new(3);
    let mut times = 0;
    for (shape, level) in boards().filter(|&(s, l)| l != Level::Easy && s.spots.len() <= 72) {
        for seed in 0..20 {
            let mut game = Game::new(shape, level, seed);
            play_randomly(&mut game, &mut rng);
            if game.won() {
                continue;
            }
            assert!(game.stuck() && game.hint().is_none());
            assert!(game.rewind());
            times += 1;
            // The very next move was the wrong one.
            let kinds: Vec<usize> = game.faces().iter().map(|&f| kind(f)).collect();
            let mut after = game.clone();
            assert!(after.redo());
            assert_eq!(solve(&Stack::new(&shape.spots), &kinds, *after.left(), 1_000_000), Outcome::Stuck);
            while let Some(pair) = game.hint() {
                let [a, b] = pair.tiles();
                assert!(game.play(a, b));
            }
            assert!(game.won());
        }
    }
    assert!(times > 20, "only {times} got stuck");
}

/// Tries every order of moves, for small stacks.
fn clears(stack: &Stack, kinds: &[usize], left: Tiles) -> bool {
    let free: Vec<usize> = stack.free_tiles(&left).iter().collect();
    left.is_empty()
        || free.iter().enumerate().any(|(n, &a)| {
            free[n + 1..].iter().any(|&b| {
                let mut next = left;
                next.remove(a);
                next.remove(b);
                kinds[a] == kinds[b] && clears(stack, kinds, next)
            })
        })
}

#[test]
fn the_solver_agrees_with_trying_everything() {
    // Three layers of four across, with the faces anywhere, so many can't be cleared.
    let spots: Vec<Spot> = (0..3).flat_map(|z| (0..4).map(move |x| Spot { x: 2 * x, y: 0, z })).collect();
    let stack = Stack::new(&spots);
    let mut rng = Rng::new(11);
    let mut found = [0; 2];
    for _ in 0..3000 {
        let mut kinds = vec![0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3];
        for i in (1..kinds.len()).rev() {
            kinds.swap(i, rng.below(i + 1));
        }
        let all = Tiles::all(12);
        let expected = clears(&stack, &kinds, all);
        match solve(&stack, &kinds, all, 10_000) {
            Outcome::Clears(plan) => {
                assert!(expected);
                let mut left = all;
                for pair in plan {
                    let [a, b] = pair.tiles();
                    assert!(kinds[a] == kinds[b] && stack.free(a, &left) && stack.free(b, &left));
                    left.remove(a);
                    left.remove(b);
                }
                assert!(left.is_empty());
            }
            Outcome::Stuck => assert!(!expected),
            Outcome::Unknown => panic!("small enough to finish"),
        }
        found[expected as usize] += 1;
    }
    assert!(found.iter().all(|&n| n > 50), "{found:?}");
}

#[test]
fn only_free_matching_tiles_go() {
    let row = |x: u8| Spot { x: 2 * x, y: 0, z: 0 };
    let stack = Stack::new(&[row(0), row(1), row(2), Spot { x: 1, y: 0, z: 1 }]);
    let free = |left: &[usize]| stack.free_tiles(&left.iter().copied().collect()).iter().collect::<Vec<_>>();
    assert_eq!(free(&[0, 1, 2, 3]), [2, 3], "the top one covers two");
    assert_eq!(free(&[0, 1, 2]), [0, 2], "the middle one is shut in");
    assert_eq!(free(&[1, 2]), [1, 2]);

    let mut game = Game::new(&shapes()[0], Level::Hard, 5);
    let free = game.free();
    let n = game.faces().len();
    for a in 0..n {
        for b in 0..n {
            let ok = a != b && free.has(a) && free.has(b) && kind(game.faces()[a]) == kind(game.faces()[b]);
            assert_eq!(game.moves().contains(&Pair::new(a, b)) && a != b, ok);
            if !ok {
                assert!(!game.play(a, b));
            }
        }
    }
    assert!(!game.can_undo() && !game.play(0, 250) && !game.play(3, 3));
}

#[test]
fn undo_redo_and_start_over() {
    let mut game = Game::new(&shapes()[0], Level::Medium, 9);
    let start = *game.left();
    let mut seen = vec![start];
    for _ in 0..12 {
        let [a, b] = game.moves()[0].tiles();
        game.play(a, b);
        seen.push(*game.left());
    }
    for expected in seen.iter().rev().skip(1) {
        assert!(game.undo());
        assert_eq!(game.left(), expected);
    }
    assert!(!game.undo() && game.hint().is_some());
    for expected in &seen[1..] {
        assert!(game.redo());
        assert_eq!(game.left(), expected);
    }
    assert!(!game.redo() && game.restart());
    assert_eq!(*game.left(), start);
    assert!(game.can_redo() && !game.restart());
    let [a, b] = game.moves()[1].tiles();
    game.play(a, b);
    assert!(!game.can_redo(), "a new move drops what was undone");
}

#[test]
fn saves_come_back_the_same() {
    let mut rng = Rng::new(5);
    for (shape, level) in boards() {
        for seed in 0..5 {
            let mut game = Game::new(shape, level, seed);
            play_randomly(&mut game, &mut rng);
            game.hint();
            for _ in 0..rng.below(20) {
                game.undo();
            }
            let data = game.save();
            let mut back = Game::load(&data).expect("loads");
            assert_eq!(back.save(), data);
            assert_eq!((back.left(), back.faces(), back.level(), back.shape()), (game.left(), game.faces(), level, game.shape()));
            assert_eq!(back.redo(), game.redo());
            assert_eq!(back.hint(), game.hint());
            assert_eq!(back.left(), game.left());
        }
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut game = Game::new(&shapes()[0], Level::Hard, 2);
    for _ in 0..5 {
        let [a, b] = game.moves()[0].tiles();
        game.play(a, b);
    }
    game.undo();
    let data = game.save();
    for n in 0..data.len() {
        assert!(Game::load(&data[..n]).is_none(), "cut short at {n}");
        for change in [1, 128, 255] {
            let mut bad = data.clone();
            bad[n] ^= change;
            // It may still make sense, but it must never panic.
            if let Some(mut g) = Game::load(&bad) {
                g.hint();
                g.redo();
            }
        }
    }
    assert!(Game::load(&[data, vec![0]].concat()).is_none());
}
