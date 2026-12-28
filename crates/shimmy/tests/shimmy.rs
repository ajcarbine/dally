use dally_rng::Rng;
use dally_shimmy::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// The tray that used to be the only one.
fn plain_tray() -> Tray {
    Tray::new((4, 5), (2, 2), 1).unwrap()
}

/// A tray drawn out, with a letter for each block, # for the main one, and a dot for each empty square.
fn read(tray: &Tray, rows: &str) -> Layout {
    let cells: Vec<char> = rows.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(cells.len(), tray.squares());
    let mut blocks = Vec::new();
    for (at, &name) in cells.iter().enumerate() {
        if name == '.' || cells[..at].contains(&name) {
            continue;
        }
        let kind = match (cells.get(at + 1) == Some(&name), cells.get(at + tray.size.0) == Some(&name)) {
            _ if name == '#' => Kind::Main,
            (false, false) => Kind::Small,
            (false, true) => Kind::Tall,
            (true, false) => Kind::Wide,
            (true, true) => panic!("only the main one is that big"),
        };
        blocks.push((kind, at));
    }
    tray.layout(blocks).expect("no overlaps")
}

/// One of everything the game can choose, each with a layout that can be solved.
fn every_choice() -> Vec<(Tray, Mix, Layout)> {
    let mut rng = Rng::new(8);
    let mut out = Vec::new();
    for size in SIZES {
        for choice in size.choices() {
            for level in LEVELS {
                let n = choice.mixes(level).len();
                if n == 0 {
                    continue;
                }
                let mix = choice.mixes(level).nth(rng.below(n)).unwrap();
                let (tray, layout) = std::iter::repeat_with(|| {
                    let tray = Tray::new(size.squares(), choice.main, rng.below(size.squares().0 - choice.main.0 + 1)).unwrap();
                    (tray, level::fill(tray, mix, &mut rng).unwrap())
                })
                .find(|&(tray, layout)| way_out(tray, layout).is_some())
                .unwrap();
                out.push((tray, mix, layout));
            }
        }
    }
    out
}

/// One step at a time, worked out the slow way, to check the fast one.
fn plain_ends(tray: &Tray, blocks: &[(Kind, usize)], block: usize) -> HashSet<usize> {
    let covers = |(kind, at): (Kind, usize)| -> Option<Vec<(usize, usize)>> {
        let ((w, h), (x, y)) = (tray.shape(kind), (at % tray.size.0, at / tray.size.0));
        let fits = x + w <= tray.size.0 && y + h <= tray.size.1;
        fits.then(|| (0..w * h).map(|n| (x + n % w, y + n / w)).collect())
    };
    let taken: HashSet<_> = blocks.iter().enumerate().filter(|&(i, _)| i != block).flat_map(|(_, &b)| covers(b).unwrap()).collect();
    let (kind, from) = blocks[block];
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    let (w, h) = (tray.size.0 as i32, tray.size.1 as i32);
    while let Some(at) = queue.pop_front() {
        let (x, y) = (at as i32 % w, at as i32 / w);
        for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if !(0..w).contains(&x) || !(0..h).contains(&y) {
                continue;
            }
            let to = (y * w + x) as usize;
            if covers((kind, to)).is_some_and(|c| c.iter().all(|c| !taken.contains(c))) && seen.insert(to) {
                queue.push_back(to);
            }
        }
    }
    seen.remove(&from);
    seen
}

fn plain_next(tray: &Tray, layout: Layout) -> HashSet<Layout> {
    let blocks = tray.blocks(layout);
    let mut out = HashSet::new();
    for i in 0..blocks.len() {
        for to in plain_ends(tray, &blocks, i) {
            let mut moved = blocks.clone();
            moved[i].1 = to;
            out.insert(tray.layout(moved).unwrap());
        }
    }
    out
}

/// Whether the main block can go straight out, worked out from what's drawn.
fn plain_done(tray: &Tray, layout: Layout) -> bool {
    let blocks = tray.blocks(layout);
    let main = blocks.iter().find(|b| b.0 == Kind::Main).unwrap().1;
    let taken: HashSet<usize> = blocks.iter().flat_map(|&(k, at)| tray.covers(k, at).unwrap()).collect();
    main % tray.size.0 == tray.opening && (main / tray.size.0 + tray.main.1..tray.size.1).all(|y| (0..tray.main.0).all(|x| !taken.contains(&(y * tray.size.0 + tray.opening + x))))
}

#[test]
fn a_block_can_turn_a_corner_in_one_move() {
    let tray = plain_tray();
    let layout = read(&tray, "AABB CDEF CDEF G##. H##.");
    // The tall block above the gap goes down one or two.
    assert_eq!(tray.slides(layout, Kind::Tall, 7).ends().collect::<Vec<_>>(), [11, 15]);
    let layout = read(&tray, "A##B A##B CDDE CFFE GH..");
    assert_eq!(tray.slides(layout, Kind::Small, 17).ends().collect::<Vec<_>>(), [18, 19]);
    let layout = read(&tray, "A##B A##B CDDE CF.E GH.I");
    assert_eq!(tray.slides(layout, Kind::Small, 13).ends().collect::<Vec<_>>(), [14, 18]);
    assert_eq!(tray.slides(layout, Kind::Small, 13).stops().collect::<Vec<_>>(), [(13, 0), (14, 0), (18, 1)]);
}

#[test]
fn a_layout_reads_back_the_same() {
    for (tray, mix, layout) in every_choice() {
        let blocks = tray.blocks(layout);
        assert!(blocks.windows(2).all(|b| b[0].1 < b[1].1), "in reading order");
        assert_eq!(tray.layout(blocks.clone()), Some(layout));
        let count = |kind| blocks.iter().filter(|b| b.0 == kind).count();
        assert_eq!((count(Kind::Main), count(Kind::Tall), count(Kind::Wide), tray.empty(layout)), (1, mix.tall, mix.wide, mix.empty));
    }
    let tray = plain_tray();
    assert!(tray.layout([(Kind::Small, 0)]).is_none(), "no main block");
    assert!(tray.layout([(Kind::Main, 0), (Kind::Main, 8)]).is_none(), "two of them");
    assert!(tray.layout([(Kind::Main, 0), (Kind::Tall, 1)]).is_none(), "an overlap");
    assert!(tray.layout([(Kind::Main, 0), (Kind::Wide, 7)]).is_none(), "off the side");
    assert!(tray.layout([(Kind::Main, 0), (Kind::Tall, 16)]).is_none(), "off the bottom");
    assert!(tray.layout([(Kind::Main, 0), (Kind::Small, 20)]).is_none(), "off the tray");
}

#[test]
fn only_real_trays() {
    assert!(Tray::new((4, 5), (2, 2), 2).is_some());
    for (size, main, opening) in [((4, 5), (2, 2), 3), ((4, 5), (0, 2), 0), ((4, 5), (5, 1), 0), ((4, 5), (1, 5), 0), ((0, 5), (1, 1), 0), ((6, 6), (2, 2), 0), ((25, 1), (1, 1), 0)] {
        assert!(Tray::new(size, main, opening).is_none(), "{size:?} {main:?} {opening}");
    }
}

/// Wander from every kind of board, checking the fast search against the slow one along the way.
#[test]
fn slides_match_a_plain_search() {
    let mut rng = Rng::new(1);
    let mut done = 0;
    for (tray, mix, mut layout) in every_choice() {
        for _ in 0..60 {
            let next: HashSet<Layout> = tray.blocks(layout).into_iter().flat_map(|(kind, at)| {
                let to = tray.slides(layout, kind, at).ends().filter(|&to| kind != Kind::Main || to != tray.out()).collect::<Vec<_>>();
                let rest: Vec<_> = tray.blocks(layout).into_iter().filter(|&b| b != (kind, at)).collect();
                to.into_iter().map(move |to| tray.layout(rest.iter().copied().chain([(kind, to)])).unwrap())
            }).collect();
            let plain = plain_next(&tray, layout);
            assert_eq!(next, plain);
            assert_eq!((tray.empty(layout), tray.way_is_clear(layout)), (mix.empty, plain_done(&tray, layout)));
            done += plain_done(&tray, layout) as usize;
            let mut all: Vec<Layout> = plain.into_iter().collect();
            all.sort_by_key(|&l| tray.blocks(l).into_iter().map(|(k, at)| (k as u8, at)).collect::<Vec<_>>());
            layout = all[rng.below(all.len())];
        }
    }
    assert!(done > 100);
}

#[test]
fn reach_has_the_fewest_moves_for_everything() {
    // Against a plain search, for every shape of the main block.
    for (size, main, opening, mix) in [
        ((4, 4), (2, 2), 1, Mix { empty: 2, tall: 2, wide: 1 }),
        ((4, 4), (1, 2), 0, Mix { empty: 2, tall: 2, wide: 3 }),
        ((4, 4), (2, 1), 2, Mix { empty: 2, tall: 3, wide: 2 }),
        ((4, 4), (1, 3), 1, Mix { empty: 3, tall: 1, wide: 2 }),
        ((4, 5), (2, 3), 0, Mix { empty: 3, tall: 0, wide: 4 }),
        ((4, 5), (2, 2), 1, Mix { empty: 2, tall: 1, wide: 5 }),
    ] {
        let tray = Tray::new(size, main, opening).unwrap();
        let mut rng = Rng::new(3);
        let (from, reach) = std::iter::repeat_with(|| level::fill(tray, mix, &mut rng).unwrap()).find_map(|from| Some((from, Reach::new(tray, from, LIMIT)?))).unwrap();
        let mut all = HashSet::from([from]);
        let mut queue = vec![from];
        while let Some(layout) = queue.pop() {
            queue.extend(plain_next(&tray, layout).into_iter().filter(|&l| all.insert(l)));
        }
        let mut away: HashMap<Layout, usize> = all.iter().filter(|&&l| plain_done(&tray, l)).map(|&l| (l, 1)).collect();
        let mut queue: VecDeque<Layout> = away.keys().copied().collect();
        while let Some(layout) = queue.pop_front() {
            let moves = away[&layout] + 1;
            for next in plain_next(&tray, layout) {
                away.entry(next).or_insert_with(|| {
                    queue.push_back(next);
                    moves
                });
            }
        }
        assert_eq!((away.len(), reach.len()), (all.len(), all.len()));
        assert_eq!(reach.most(), *away.values().max().unwrap());
        assert_eq!((0..=reach.most() + 1).map(|n| reach.taking(n).len()).sum::<usize>(), all.len());
        for moves in 1..=reach.most() {
            assert!(reach.taking(moves).iter().all(|l| away[l] == moves));
        }
        assert_eq!(way_out(tray, from).unwrap().len(), away[&from]);
        assert!(Reach::new(tray, from, all.len() - 1).is_none() && Reach::new(tray, from, all.len()).is_some());
    }
}

#[test]
fn the_longest_board_in_the_first_tray() {
    // It was found by going through every board there is.
    let tray = plain_tray();
    let mut rng = Rng::new(0);
    let mix = Mix { empty: 2, tall: 3, wide: 2 };
    let most = (0..60).filter_map(|_| Some(Reach::new(tray, level::fill(tray, mix, &mut rng)?, LIMIT)?.most())).max();
    assert_eq!(most, Some(Level::Expert.moves().1));
}

#[test]
fn every_level_has_choices_at_every_size() {
    for size in SIZES {
        for level in LEVELS {
            let mixes: usize = size.choices().iter().map(|c| c.mixes(level).len()).sum();
            assert!(mixes >= 2, "{size:?} {level:?}");
        }
        for choice in size.choices() {
            assert!(choice.main.1 < 3 || choice.empty > 2, "three long needs three empty");
        }
    }
    // They don't overlap, and there's room between them.
    assert!(LEVELS.windows(2).all(|l| l[0].moves().1 + 5 < l[1].moves().0));
}

#[test]
fn puzzles_vary() {
    for size in SIZES {
        let games: Vec<Game> = (0..60).map(|seed| Game::new(size, Level::Easy, seed)).collect();
        assert!(games.iter().all(|g| g.size() == size && g.tray().size == size.squares()));
        let each = |of: &dyn Fn(&Game) -> usize| games.iter().map(of).collect::<HashSet<_>>().len();
        assert_eq!(each(&|g| g.tray().main.0 * 10 + g.tray().main.1), 5, "shapes");
        assert_eq!(each(&|g| g.tray().empty(g.layout())), 3, "empty squares");
        assert!(each(&|g| g.tray().opening) >= size.squares().0, "openings");
    }
}

/// Hints alone solve it, in exactly the fewest moves.
fn hints_solve(level: Level, seeds: std::ops::Range<u64>) {
    for (size, seed) in SIZES.into_iter().flat_map(|size| seeds.clone().map(move |seed| (size, seed))) {
        let mut game = Game::new(size, level, seed);
        let (low, high) = level.moves();
        assert!((low..=high).contains(&game.fewest()));
        let mut left = game.fewest();
        while let Some((block, to)) = game.hint() {
            assert!(game.slide(block, to));
            left -= 1;
        }
        assert!(game.solved() && left == 0, "{size:?} {level:?} {seed}");
        assert_eq!(game.moves() as usize, game.fewest());
    }
}

#[test]
fn hints_solve_easy() {
    hints_solve(Level::Easy, 0..40);
}
#[test]
fn hints_solve_medium() {
    hints_solve(Level::Medium, 0..16);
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
    for (size, level) in SIZES.into_iter().flat_map(|size| LEVELS.map(|level| (size, level))) {
        let mut rng = Rng::new(level as u64);
        let mut game = Game::new(size, level, 5);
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
        let mut game = Game::new(Size::Medium, Level::Easy, seed);
        let Some((block, stops)) = (0..game.kinds().len()).find_map(|b| {
            let ends: Vec<usize> = game.slides(b)?.ends().collect();
            (ends.len() == 2 && game.kinds()[b] != Kind::Main).then_some((b, ends))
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
    let mut game = Game::new(Size::Medium, Level::Medium, 9);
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
    let mut game = Game::new(Size::Large, Level::Easy, 3);
    let before = game.places().to_vec();
    for block in 0..=game.kinds().len() {
        let ends: Vec<usize> = game.slides(block).map(|s| s.ends().collect()).unwrap_or_default();
        for to in (0..40).filter(|to| !ends.contains(to)) {
            assert!(!game.slide(block, to));
        }
    }
    assert_eq!((game.places().to_vec(), game.moves()), (before, 0));
}

/// With only the last move to come. Also gives the main block, and where it was a move ago.
fn nearly(size: Size, seed: u64) -> (Game, usize, usize) {
    let mut game = Game::new(size, Level::Easy, seed);
    let main = game.kinds().iter().position(|&k| k == Kind::Main).unwrap();
    loop {
        let (from, (block, to)) = (game.places()[main] as usize, game.hint().unwrap());
        assert!(game.slide(block, to));
        if game.tray().way_is_clear(game.layout()) {
            return (game, main, from);
        }
    }
}

#[test]
fn the_last_move_is_yours() {
    let mut detours = 0;
    for (size, seed) in SIZES.into_iter().flat_map(|size| (0..20).map(move |seed| (size, seed))) {
        // A clear way out doesn't solve it. Going out is one more move.
        let (mut game, main, from) = nearly(size, seed);
        let (goal, out) = (game.tray().goal(), game.tray().out());
        assert!(!game.solved());
        assert_eq!((game.moves() as usize, game.hint()), (game.fewest() - 1, Some((main, out))));
        // It's kept that way.
        assert!(!Game::load(&game.save()).unwrap().solved());
        assert!(game.slide(main, out) && game.solved());
        assert_eq!((game.moves() as usize, game.hint()), (game.fewest(), None));
        assert!(Game::load(&game.save()).unwrap().solved());
        assert_eq!(game.slides(main).unwrap().ends().collect::<Vec<_>>(), [goal]);
        // Undo only takes back the last one.
        assert!(game.undo() && !game.solved());
        assert_eq!(game.moves() as usize, game.fewest() - 1);
        assert!(game.tray().way_is_clear(game.layout()));
        // It can't go out from where it was before that.
        assert!(game.undo());
        assert_eq!(game.places()[main] as usize, from);
        assert!(!game.slide(main, out));
        assert!(game.redo() && game.redo() && game.solved());
        // Moving something else first is a move too. Sometimes nothing else can, or it's in the way.
        game.undo();
        let other = (0..game.kinds().len()).filter(|&b| b != main).find_map(|b| {
            let clear = |&to: &usize| {
                let mut moved = game.clone();
                moved.slide(b, to) && moved.tray().way_is_clear(moved.layout())
            };
            Some((b, game.slides(b)?.ends().find(clear)?))
        });
        let Some((other, to)) = other else { continue };
        assert!(game.slide(other, to) && !game.solved());
        let moves = game.moves(); // it could be more of the last one
        assert!(game.slide(main, out) && game.solved());
        assert_eq!(game.moves(), moves + 1);
        detours += 1;
    }
    assert!(detours > 0);
}

/// A game that starts like this, saved as the first version did. Also its main block.
fn starting(rows: &str) -> (Game, usize) {
    let tray = plain_tray();
    let (kinds, places): (Vec<u8>, Vec<u8>) = tray.blocks(read(&tray, rows)).into_iter().map(|(kind, at)| (kind as u8, at as u8)).unzip();
    let main = kinds.iter().position(|&k| k == Kind::Main as u8).unwrap();
    let mut data = vec![1, 0, kinds.len() as u8];
    data.extend(kinds);
    data.extend(&places);
    data.extend(places); // where they are now
    data.extend([0, 0, 0, 0, u8::MAX]); // no moves
    data.extend([0; 8]); // nothing to undo or redo
    (Game::load(&data).expect("loads"), main)
}
/// Where the main block ends up in those.
const GOAL: usize = 13;
const OUT: usize = 17;

#[test]
fn straight_down_and_out_is_one_move() {
    let above = "ABCD EFGH I##J I##J K..M";
    let (mut game, main) = starting(above);
    assert_eq!((game.fewest(), game.hint()), (1, Some((main, OUT))));
    assert_eq!(game.slides(main).unwrap().stops().collect::<Vec<_>>(), [(9, 0), (GOAL, 0), (OUT, 1)]);
    assert!(game.slide(main, OUT) && game.solved());
    assert_eq!(game.moves(), 1);
    assert!(game.undo());
    assert_eq!((game.places()[main], game.moves()), (9, 0));

    // Stopping at the opening on the way makes no difference.
    assert!(game.slide(main, GOAL) && !game.solved() && game.slide(main, OUT) && game.solved());
    assert_eq!(game.moves(), 1);
    assert!(game.undo());
    assert_eq!((game.places()[main], game.moves()), (9, 0));

    // Moving another block in between does.
    let small = game.places().iter().position(|&at| at == 5).unwrap();
    assert!(game.slide(main, GOAL) && game.slide(small, 9) && game.slide(main, OUT));
    assert_eq!(game.moves(), 3);

    // From the opening, up and back down is all in line too.
    let (mut game, main) = starting("ABCD EFGH I..J K##M K##M");
    assert_eq!(game.fewest(), 1);
    assert!(game.slide(main, 9) && game.slide(main, OUT) && game.solved());
    assert_eq!(game.moves(), 1);
}

#[test]
fn in_from_the_side_and_then_out_is_two_moves() {
    for rows in ["ABCD EFGH IJKM ##.N ##.O", "ABCD EFGH IJKM N.## O.##"] {
        let (mut game, main) = starting(rows);
        let from = game.places()[main];
        assert_eq!(game.fewest(), 2);
        // It can't be done all at once.
        assert_eq!(game.slides(main).unwrap().ends().collect::<Vec<_>>(), [GOAL]);
        assert!(!game.slide(main, OUT));
        assert!(game.slide(main, GOAL) && !game.solved());
        assert_eq!((game.moves(), game.hint()), (1, Some((main, OUT))));
        assert!(game.slide(main, OUT) && game.solved());
        assert_eq!(game.moves(), 2);
        // Undo takes back one at a time.
        assert!(game.undo());
        assert_eq!((game.places()[main] as usize, game.moves()), (GOAL, 1));
        assert!(game.undo());
        assert_eq!((game.places()[main], game.moves()), (from, 0));
    }
}

#[test]
fn only_the_main_block_goes_out() {
    for (size, seed) in SIZES.into_iter().flat_map(|size| (0..20).map(move |seed| (size, seed))) {
        let (game, main, _) = nearly(size, seed);
        for block in (0..game.kinds().len()).filter(|&b| b != main) {
            assert!(game.slides(block).unwrap().ends().all(|to| game.tray().covers(game.kinds()[block], to).is_some()));
        }
    }
}

#[test]
fn nothing_moves_once_solved_until_undo() {
    let mut game = Game::new(Size::Small, Level::Easy, 2);
    while let Some((block, to)) = game.hint() {
        game.slide(block, to);
    }
    let (block, to) = any_slide(&game, &mut Rng::new(1));
    assert!(!game.slide(block, to));
    assert!(game.undo() && !game.solved());
}

#[test]
fn saves_come_back_whole() {
    for (size, level) in SIZES.into_iter().flat_map(|size| LEVELS.map(|level| (size, level))) {
        let mut rng = Rng::new(4);
        let mut game = Game::new(size, level, 4);
        for _ in 0..25 {
            let (block, to) = any_slide(&game, &mut rng);
            game.slide(block, to);
        }
        game.undo();
        let data = game.save();
        let mut back = Game::load(&data).expect("loads");
        assert_eq!(back.save(), data);
        assert_eq!((back.tray(), back.fewest(), back.level(), back.moves()), (game.tray(), game.fewest(), level, game.moves()));
        assert!(back.redo() && game.redo());
        assert_eq!(back.places(), game.places());
    }
}

#[test]
fn saves_from_the_first_version_open() {
    // Two moves in, with one undone.
    let (mut game, main) = starting("ABCD EFGH IJKM ##.N ##.O");
    assert!(game.slide(main, GOAL) && game.slide(main, OUT) && game.undo());
    assert_eq!((game.fewest(), game.size(), game.level()), (2, Size::Medium, Level::Easy));
    let mut old = game.save();
    // The new one only adds the tray and the fewest moves.
    old.splice(..8, [1]);
    let back = Game::load(&old).expect("loads");
    assert_eq!(back.save(), game.save());
    assert!(back.can_redo() && back.can_undo());
}

#[test]
fn damaged_saves_are_refused() {
    let mut game = Game::new(Size::Small, Level::Easy, 6);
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
    for (size, level) in SIZES.into_iter().flat_map(|size| LEVELS.map(|level| (size, level))) {
        assert_eq!(Game::new(size, level, 77).save(), Game::new(size, level, 77).save());
        assert_ne!(Game::new(size, level, 77).save(), Game::new(size, level, 78).save());
    }
}
