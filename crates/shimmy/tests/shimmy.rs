use dally_rng::Rng;
use dally_shimmy::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// A tray drawn out, with a letter for each block and a dot for each empty square.
fn read(rows: &str) -> Layout {
    let cells: Vec<char> = rows.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(cells.len(), SQUARES);
    let mut blocks = Vec::new();
    for (at, &name) in cells.iter().enumerate() {
        if name == '.' || cells[..at].contains(&name) {
            continue;
        }
        let kind = match (cells.get(at + 1) == Some(&name), cells.get(at + W) == Some(&name)) {
            (false, false) => Kind::Small,
            (false, true) => Kind::Tall,
            (true, false) => Kind::Wide,
            (true, true) => Kind::Large,
        };
        blocks.push((kind, at));
    }
    Layout::new(blocks).expect("no overlaps")
}

/// One step at a time, worked out the slow way, to check the fast one.
fn plain_ends(blocks: &[(Kind, usize)], block: usize) -> HashSet<usize> {
    let taken: HashSet<usize> = blocks.iter().enumerate().filter(|&(i, _)| i != block).flat_map(|(_, &(k, at))| k.squares(at).unwrap()).collect();
    let (kind, from) = blocks[block];
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        let (x, y) = (at as i32 % 4, at as i32 / 4);
        for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if !(0..4).contains(&x) || !(0..5).contains(&y) {
                continue;
            }
            let to = (y * 4 + x) as usize;
            if kind.squares(to).is_some_and(|mut s| s.all(|c| !taken.contains(&c))) && seen.insert(to) {
                queue.push_back(to);
            }
        }
    }
    seen.remove(&from);
    seen
}

fn plain_next(layout: Layout) -> HashSet<Layout> {
    let blocks: Vec<_> = layout.blocks().collect();
    let mut out = HashSet::new();
    for i in 0..blocks.len() {
        for to in plain_ends(&blocks, i) {
            let mut moved = blocks.clone();
            moved[i].1 = to;
            out.insert(Layout::new(moved).unwrap());
        }
    }
    out
}

#[test]
fn a_block_can_turn_a_corner_in_one_move() {
    let layout = read("AABB CDEF CDEF GLL. HLL.");
    // The tall block above the gap goes down one or two.
    assert_eq!(layout.slides(Kind::Tall, 7).ends().collect::<Vec<_>>(), [11, 15]);
    let layout = read("ALLB ALLB CDDE CFFE GH..");
    assert_eq!(layout.slides(Kind::Small, 17).ends().collect::<Vec<_>>(), [18, 19]);
    let layout = read("ALLB ALLB CDDE CF.E GH.I");
    assert_eq!(layout.slides(Kind::Small, 13).ends().collect::<Vec<_>>(), [14, 18]);
    assert_eq!(layout.slides(Kind::Small, 13).stops().collect::<Vec<_>>(), [(13, 0), (14, 0), (18, 1)]);
}

#[test]
fn slides_match_a_plain_search() {
    for (n, &mix) in Level::Hard.mixes().iter().enumerate() {
        let boards = Boards::new(mix, 60);
        let all = boards.taking(0, 60);
        let mut rng = Rng::new(n as u64);
        for _ in 0..1500 {
            let layout = all[rng.below(all.len())];
            let mut next = HashSet::new();
            layout.next(|l| _ = next.insert(l));
            assert_eq!(next, plain_next(layout));
            assert_eq!(layout.empty(), 2);
        }
    }
}

#[test]
fn boards_are_sorted_by_fewest_moves() {
    // A small mix, against a plain search from every solved board.
    let boards = Boards::new(Mix { tall: 0, wide: 5 }, usize::MAX - 1);
    let all = boards.taking(0, boards.most());
    let mut away: HashMap<Layout, usize> = all.iter().filter(|l| l.solved()).map(|&l| (l, 0)).collect();
    let mut queue: VecDeque<Layout> = away.keys().copied().collect();
    while let Some(layout) = queue.pop_front() {
        let moves = away[&layout] + 1;
        for next in plain_next(layout) {
            away.entry(next).or_insert_with(|| {
                queue.push_back(next);
                moves
            });
        }
    }
    assert_eq!((away.len(), boards.most()), (8114, 56));
    assert_eq!(all.len(), away.len());
    for moves in 0..=boards.most() {
        assert!(boards.taking(moves, moves).iter().all(|l| away[l] == moves));
    }
}

#[test]
fn every_mix_has_boards_of_every_length() {
    for level in LEVELS {
        let (low, high) = level.moves();
        for &mix in level.mixes() {
            let boards = Boards::new(mix, high);
            assert!(boards.most() >= low, "{level:?} {mix:?}");
            assert!(boards.taking(low, high).len() >= 300, "{level:?} {mix:?}");
            assert!((low..=boards.most()).all(|n| !boards.taking(n, n).is_empty()));
        }
    }
    // They don't overlap, and there's room between them.
    assert!(LEVELS.windows(2).all(|l| l[0].moves().1 + 5 < l[1].moves().0));
}

/// Hints alone solve it, in exactly the fewest moves.
fn hints_solve(level: Level, seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let mut game = Game::new(level, seed);
        let (low, high) = level.moves();
        assert!((low..=high).contains(&game.fewest()));
        let mut left = game.fewest();
        while let Some((block, to)) = game.hint() {
            assert!(game.slide(block, to));
            left -= 1;
        }
        assert!(game.solved() && left == 0, "{level:?} {seed}");
        assert_eq!(game.moves() as usize, game.fewest());
    }
}

#[test]
fn hints_solve_easy() {
    hints_solve(Level::Easy, 0..30);
}
#[test]
fn hints_solve_medium() {
    hints_solve(Level::Medium, 0..12);
}
#[test]
fn hints_solve_hard() {
    hints_solve(Level::Hard, 0..8);
}
#[test]
fn hints_solve_expert() {
    hints_solve(Level::Expert, 0..4);
}

/// Any block that can move, and somewhere it can go.
fn any_slide(game: &Game, rng: &mut Rng) -> (usize, usize) {
    let all: Vec<_> = (0..game.kinds().len()).flat_map(|b| game.slides(b).unwrap().ends().map(move |to| (b, to)).collect::<Vec<_>>()).collect();
    all[rng.below(all.len())]
}

#[test]
fn you_can_never_get_stuck() {
    for level in LEVELS {
        let mut rng = Rng::new(level as u64);
        let mut game = Game::new(level, 5);
        for n in 0..400 {
            let (block, to) = any_slide(&game, &mut rng);
            game.slide(block, to);
            if game.solved() {
                game.undo();
            }
            if n % 80 == 0 {
                assert!(game.hint().is_some());
            }
        }
    }
}

#[test]
fn sliding_the_same_block_again_is_one_move() {
    let mut found = false;
    for seed in 0..60 {
        let mut game = Game::new(Level::Easy, seed);
        let Some((block, stops)) = (0..game.kinds().len()).find_map(|b| {
            let ends: Vec<usize> = game.slides(b)?.ends().collect();
            (ends.len() == 2 && game.kinds()[b] != Kind::Large).then_some((b, ends))
        }) else {
            continue;
        };
        found = true;
        let from = game.places()[block] as usize;
        assert!(game.slide(block, stops[0]) && game.slide(block, stops[1]));
        assert_eq!(game.moves(), 1);
        // Back where it began, there's no move.
        assert!(game.slide(block, from));
        assert_eq!((game.moves(), game.can_undo()), (0, false));
        // Undo takes back all of it.
        assert!(game.slide(block, stops[0]) && game.slide(block, stops[1]) && game.undo());
        assert_eq!((game.moves(), game.places()[block] as usize), (0, from));
        assert!(game.redo());
        assert_eq!((game.moves(), game.places()[block] as usize), (1, stops[1]));
    }
    assert!(found);
}

#[test]
fn undo_redo_and_starting_over() {
    let mut rng = Rng::new(9);
    let mut game = Game::new(Level::Medium, 9);
    let mut seen = vec![(game.places().to_vec(), 0)];
    while seen.len() < 40 {
        let (block, to) = any_slide(&game, &mut rng);
        let moves = game.moves();
        game.slide(block, to);
        if game.moves() > moves {
            seen.push((game.places().to_vec(), game.moves()));
        } else {
            // It carried on the last move, or took it back.
            seen.truncate(game.moves() as usize + 1);
            *seen.last_mut().unwrap() = (game.places().to_vec(), game.moves());
        }
    }
    let end = seen.last().unwrap().clone();
    assert!(game.restart());
    assert_eq!((game.places().to_vec(), game.moves()), seen[0]);
    assert!(!game.restart());
    assert!(game.undo());
    for was in seen.iter().rev().skip(1) {
        assert!(game.undo());
        assert_eq!((game.places().to_vec(), game.moves()), *was);
    }
    assert!(!game.undo());
    while game.can_redo() {
        game.redo();
    }
    assert_eq!(game.moves(), 0, "the last thing was starting over");
    game.undo();
    assert_eq!((game.places().to_vec(), game.moves()), end);
}

#[test]
fn only_real_slides_count() {
    let mut game = Game::new(Level::Easy, 3);
    let before = game.places().to_vec();
    for block in 0..=game.kinds().len() {
        let ends: Vec<usize> = game.slides(block).map(|s| s.ends().collect()).unwrap_or_default();
        for to in (0..SQUARES + 3).filter(|to| !ends.contains(to)) {
            assert!(!game.slide(block, to));
        }
    }
    assert_eq!((game.places().to_vec(), game.moves()), (before, 0));
}

#[test]
fn nothing_moves_once_solved_until_undo() {
    let mut game = Game::new(Level::Easy, 2);
    while let Some((block, to)) = game.hint() {
        game.slide(block, to);
    }
    let (block, to) = any_slide(&game, &mut Rng::new(1));
    assert!(!game.slide(block, to));
    assert!(game.undo() && !game.solved());
}

#[test]
fn saves_come_back_whole() {
    for level in LEVELS {
        let mut rng = Rng::new(4);
        let mut game = Game::new(level, 4);
        for _ in 0..25 {
            let (block, to) = any_slide(&game, &mut rng);
            game.slide(block, to);
        }
        game.undo();
        let data = game.save();
        let mut back = Game::load(&data).expect("loads");
        assert_eq!(back.save(), data);
        assert_eq!((back.fewest(), back.level(), back.moves()), (game.fewest(), level, game.moves()));
        assert!(back.redo() && game.redo());
        assert_eq!(back.places(), game.places());
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut game = Game::new(Level::Easy, 6);
    let (block, to) = any_slide(&game, &mut Rng::new(6));
    game.slide(block, to);
    let data = game.save();
    assert!((0..data.len()).all(|n| Game::load(&data[..n]).is_none()));
    assert!(Game::load(&[data.clone(), vec![0]].concat()).is_none());
    // Whatever's changed, it's refused, or it still works.
    for i in 0..data.len() {
        for value in [0, 1, 9, 19, 200, 255] {
            let mut data = data.clone();
            data[i] = value;
            if let Some(mut game) = Game::load(&data) {
                game.hint();
                game.undo();
                game.redo();
            }
        }
    }
}

#[test]
fn a_seed_always_gives_the_same_board() {
    for level in LEVELS {
        assert_eq!(Game::new(level, 77).save(), Game::new(level, 77).save());
        assert_ne!(Game::new(level, 77).save(), Game::new(level, 78).save());
    }
}
