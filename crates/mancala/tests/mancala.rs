use dally_mancala::board::{across, hollow};
use dally_mancala::{Board, Game, HOLLOWS, Level, PITS, Settings, Sown, Why, YOU, player, store};
use dally_rng::Rng;

const ONE: Settings = Settings { two: false, level: Level::Easy, stones: 4, first: 0 };
const TWO: Settings = Settings { two: true, ..ONE };

fn open(board: &Board, side: usize) -> Vec<usize> {
    (0..PITS).filter(|&pit| board.stones(side, pit) > 0).collect()
}
fn any(board: &Board, side: usize, rng: &mut Rng) -> usize {
    let open = open(board, side);
    open[rng.below(open.len())]
}

/// A person plays at random, for up to `moves` moves.
fn play(game: &mut Game, rng: &mut Rng, moves: usize) {
    for _ in 0..moves {
        while game.step() {}
        let Some(side) = game.turn() else { return };
        assert!(game.sow(any(game.board(), side, rng)));
    }
    while game.step() {}
}

/* ---------- Rules ---------- */
#[test]
fn sowing_passes_your_store_and_skips_the_other() {
    let mut board = Board([0, 1, 0, 0, 0, 9, 0, 1, 1, 1, 1, 1, 1, 0]);
    let sown = board.sow(0, 5).unwrap();
    // Through its own store and all of the other side, then past the other store.
    assert_eq!(board.0, [1, 2, 0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 0]);
    assert_eq!(sown, Sown { last: 1, captured: 0, again: false });
}

#[test]
fn ending_in_your_store_goes_again() {
    for side in 0..2 {
        let mut board = Board::new(4);
        let sown = board.sow(side, 2).unwrap();
        assert_eq!((sown.last, sown.again), (store(side), true));
        assert!(!board.sow(side, 0).unwrap().again);
    }
}

#[test]
fn ending_in_your_own_empty_pit_captures() {
    let mut board = Board([1, 0, 0, 0, 0, 2, 0, 1, 1, 1, 1, 5, 1, 0]);
    let sown = board.sow(0, 0).unwrap();
    assert_eq!((sown.last, sown.captured), (1, 6));
    assert_eq!(board.0, [0, 0, 0, 0, 0, 2, 6, 1, 1, 1, 1, 0, 1, 0]);
}

#[test]
fn nothing_is_captured_without_stones_across() {
    let mut board = Board([1, 0, 0, 0, 0, 2, 0, 1, 1, 1, 1, 0, 1, 0]);
    assert_eq!(board.sow(0, 0).unwrap().captured, 0);
    assert_eq!(board.0, [0, 1, 0, 0, 0, 2, 0, 1, 1, 1, 1, 0, 1, 0]);
}

#[test]
fn nothing_is_captured_on_the_other_side() {
    let mut board = Board([3, 3, 0, 0, 0, 2, 0, 0, 1, 1, 1, 1, 1, 0]);
    let sown = board.sow(0, 5).unwrap();
    assert_eq!((sown.last, sown.captured), (7, 0));
}

#[test]
fn a_full_lap_ends_where_it_began_and_captures() {
    let mut board = Board([13, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0]);
    let sown = board.sow(0, 0).unwrap();
    assert_eq!((sown.last, sown.captured), (0, 3));
}

#[test]
fn the_last_stones_go_to_whoever_has_them() {
    let mut board = Board([0, 0, 0, 0, 0, 1, 10, 2, 0, 3, 0, 0, 0, 20]);
    let sown = board.sow(0, 5).unwrap();
    assert!(board.over());
    // It ended in the store, but there's nothing left to sow.
    assert!(!sown.again);
    assert_eq!((board.stored(0), board.stored(1)), (11, 25));
}

/// The rules again, one stone at a time and as plainly as possible.
fn sow_plainly(mut b: Vec<u8>, side: usize, pit: usize) -> (Vec<u8>, bool) {
    let (mine, theirs) = if side == 0 { (6, 13) } else { (13, 6) };
    let own = |h: usize| h != mine && h / 7 == side;
    let mut at = pit + 7 * side;
    let mut hand = std::mem::take(&mut b[at]);
    while hand > 0 {
        at = if at == 13 { 0 } else { at + 1 };
        if at != theirs {
            b[at] += 1;
            hand -= 1;
        }
    }
    if own(at) && b[at] == 1 && b[12 - at] > 0 {
        b[mine] += 1 + b[12 - at];
        b[at] = 0;
        b[12 - at] = 0;
    }
    if b[..6].iter().all(|&n| n == 0) || b[7..13].iter().all(|&n| n == 0) {
        for h in 0..6 {
            b[6] += std::mem::take(&mut b[h]);
            b[13] += std::mem::take(&mut b[h + 7]);
        }
    }
    (b, at == mine)
}

#[test]
fn the_rules_match_a_plain_version() {
    for seed in 0..2000 {
        let mut rng = Rng::new(seed);
        let (mut board, mut side) = (Board::new(3 + (seed % 4) as u8), 0);
        let total = board.total();
        while !board.over() {
            let pit = any(&board, side, &mut rng);
            let (plain, again) = sow_plainly(board.0.to_vec(), side, pit);
            let sown = board.sow(side, pit).unwrap();
            assert_eq!(board.0.to_vec(), plain);
            assert_eq!(sown.again, again && !board.over());
            assert_eq!(board.total(), total);
            if !again {
                side = 1 - side;
            }
        }
        assert_eq!(u32::from(board.stored(0)) + u32::from(board.stored(1)), total);
    }
}

#[test]
fn looking_shows_what_sowing_does() {
    let mut rng = Rng::new(7);
    let mut game = Game::new(TWO, 7);
    while let Some(side) = game.turn() {
        let pit = any(game.board(), side, &mut rng);
        let seen = game.look(pit).unwrap();
        assert_eq!(seen.from, hollow(side, pit));
        assert_eq!(seen.path.len(), game.board().stones(side, pit).into());
        assert_eq!(seen.path.last(), Some(&seen.sown.last));
        assert!(game.sow(pit));
        assert_eq!(game.last(), Some(&seen));
    }
    assert!((0..=PITS).all(|pit| game.look(pit).is_none()));
}

#[test]
fn empty_pits_cannot_be_sown() {
    let mut game = Game::new(TWO, 0);
    assert!(game.sow(2));
    assert!(!game.sow(2) && !game.sow(PITS) && !game.sow(200));
    assert_eq!(game.turn(), Some(0));
}

/* ---------- The computer ---------- */
/// Every line of play, with nothing skipped.
fn plainly(board: &Board, side: usize, ahead: u32) -> i32 {
    if ahead == 0 || board.over() {
        let (a, b) = (i32::from(board.stored(side)), i32::from(board.stored(1 - side)));
        let half = board.total() as i32 / 2;
        return a - b + 100 * (i32::from(a > half) - i32::from(b > half));
    }
    open(board, side).into_iter().map(|pit| after_plainly(board, side, pit, ahead)).max().unwrap()
}
fn after_plainly(board: &Board, side: usize, pit: usize, ahead: u32) -> i32 {
    let mut next = *board;
    if next.sow(side, pit).unwrap().again { plainly(&next, side, ahead - 1) } else { -plainly(&next, 1 - side, ahead - 1) }
}

#[test]
fn skipping_lines_of_play_never_changes_the_choice() {
    for seed in 0..150 {
        let mut rng = Rng::new(seed);
        let (mut board, mut side) = (Board::new(3 + (seed % 4) as u8), 0);
        for _ in 0..seed % 25 {
            if board.over() {
                break;
            }
            let pit = any(&board, side, &mut rng);
            if !board.sow(side, pit).unwrap().again {
                side = 1 - side;
            }
        }
        if board.over() {
            continue;
        }
        for ahead in 1..=5 {
            let values: Vec<_> = open(&board, side).into_iter().map(|pit| (pit, after_plainly(&board, side, pit, ahead))).collect();
            let top = values.iter().map(|&(_, v)| v).max().unwrap();
            let equal: Vec<_> = values.iter().filter(|&&(_, v)| v == top).map(|&(pit, _)| pit).collect();
            for _ in 0..4 {
                assert!(equal.contains(&player::best(&board, side, ahead, &mut rng)), "{board:?}, {ahead} ahead");
            }
        }
    }
}

/// How many games out of `games` the first player here wins, with a tie as half. They share each
/// opening, which is a few moves at random, and take turns going first.
fn wins(stones: u8, games: u64, players: [&dyn Fn(&Board, usize, &mut Rng) -> usize; 2]) -> f32 {
    let mut won = 0.0;
    for n in 0..games {
        let mut rng = Rng::new(n / 2);
        let (mut board, mut side) = (Board::new(stones), (n % 2) as usize);
        let mut moves = 0;
        while !board.over() {
            let pit = if moves < 3 { any(&board, side, &mut rng) } else { players[side](&board, side, &mut rng) };
            moves += 1;
            if !board.sow(side, pit).unwrap().again {
                side = 1 - side;
            }
        }
        won += [1.0, 0.5, 0.0][(1 + (i32::from(board.stored(1)) - i32::from(board.stored(0))).signum()) as usize];
    }
    won / games as f32
}

fn level(level: Level) -> impl Fn(&Board, usize, &mut Rng) -> usize {
    move |board, side, rng| player::choose(board, side, level, rng)
}

#[test]
fn each_level_beats_the_one_below() {
    for stones in 3..=6 {
        let share = wins(stones, 200, [&level(Level::Medium), &level(Level::Easy)]);
        assert!(share > 0.8, "Medium won {share} with {stones}");
        let share = wins(stones, 60, [&level(Level::Hard), &level(Level::Medium)]);
        assert!(share > 0.65, "Hard won {share} with {stones}");
    }
}

/// Somebody new notices a move that goes again or captures half the time, and otherwise picks any.
#[test]
fn a_beginner_can_beat_easy() {
    let beginner = |board: &Board, side: usize, rng: &mut Rng| {
        let good = open(board, side).into_iter().find(|&pit| board.clone().sow(side, pit).is_some_and(|s| s.again || s.captured > 0));
        good.filter(|_| rng.below(2) == 0).unwrap_or_else(|| any(board, side, rng))
    };
    for stones in 3..=6 {
        let share = wins(stones, 400, [&beginner, &level(Level::Easy)]);
        assert!(share > 0.38, "won {share} with {stones}");
    }
}

/* ---------- The game ---------- */
#[test]
fn whoever_goes_first_goes_first() {
    for first in 0..2 {
        let mut game = Game::new(Settings { first, ..ONE }, 3);
        assert_eq!(game.turn(), Some(first));
        assert_eq!(game.step(), first != YOU);
        // There's nothing of yours to take back yet.
        assert!(!game.can_undo() && !game.undo() && !game.restart());
    }
}

#[test]
fn undo_takes_back_your_move_and_the_reply() {
    let mut rng = Rng::new(5);
    let mut game = Game::new(Settings { first: 1, ..ONE }, 5);
    while game.step() {}
    let mut seen = Vec::new();
    while game.yours() {
        seen.push((*game.board(), game.last().cloned()));
        play(&mut game, &mut rng, 1);
    }
    let end = *game.board();
    for (board, last) in seen.iter().rev() {
        assert!(game.undo());
        assert!(game.yours());
        assert_eq!((game.board(), game.last()), (board, last.as_ref()));
    }
    assert!(!game.undo());
    while game.redo() {}
    assert_eq!(*game.board(), end);
}

#[test]
fn undo_takes_back_one_move_with_two_people() {
    let mut game = Game::new(TWO, 1);
    assert!(game.sow(0));
    let before = *game.board();
    assert!(game.sow(0) && game.undo());
    assert_eq!((*game.board(), game.turn()), (before, Some(1)));
    assert!(game.redo() && game.undo() && game.undo() && !game.undo());
    assert_eq!(*game.board(), Board::new(4));
}

#[test]
fn the_computer_does_the_same_again_if_you_do() {
    for seed in 0..40 {
        let mut game = Game::new(ONE, seed);
        game.sow(0);
        while game.step() {}
        let after = *game.board();
        game.undo();
        game.sow(0);
        while game.step() {}
        assert_eq!(*game.board(), after);
    }
}

#[test]
fn starting_over_can_be_undone_with_redo() {
    let mut game = Game::new(ONE, 9);
    play(&mut game, &mut Rng::new(9), 5);
    let after = *game.board();
    assert!(game.restart());
    assert_eq!(*game.board(), Board::new(4));
    while game.redo() {}
    assert_eq!(*game.board(), after);
}

#[test]
fn saves_come_back_the_same() {
    for seed in 0..60 {
        let mut rng = Rng::new(seed);
        let settings = Settings { two: seed % 2 == 0, level: Level::ALL[seed as usize % 3], stones: 3 + (seed % 4) as u8, first: seed as usize / 2 % 2 };
        let mut game = Game::new(settings, seed);
        let moves = rng.below(30);
        play(&mut game, &mut rng, moves);
        for _ in 0..rng.below(4) {
            game.undo();
        }
        let save = game.save();
        let mut back = Game::load(&save).unwrap();
        assert_eq!(back.save(), save);
        assert_eq!((back.board(), back.turn(), back.last(), back.settings()), (game.board(), game.turn(), game.last(), settings));
        while game.redo() {
            assert!(back.redo());
            assert_eq!(back.board(), game.board());
        }
        // No damaged save should panic.
        for cut in 0..save.len() {
            let _ = Game::load(&save[..cut]);
            let mut bad = save.clone();
            bad[cut] ^= 1 << rng.below(8);
            let _ = Game::load(&bad);
        }
    }
}

/* ---------- Hints ---------- */
#[test]
fn hints_say_what_a_move_does() {
    let why = |cells: [u8; HOLLOWS], pit| player::why(&Board(cells), 0, pit);
    assert_eq!(why([4, 4, 4, 4, 4, 4, 0, 4, 4, 4, 4, 4, 4, 0], 2), Why::Again);
    assert_eq!(why([1, 0, 0, 0, 0, 2, 0, 1, 1, 1, 1, 5, 1, 0], 0), Why::Capture(6));
    // The other side's first pit would end in its empty second, across from five stones.
    let cells = [0, 0, 1, 0, 5, 0, 0, 1, 0, 0, 2, 0, 0, 0];
    assert_eq!(across(8), 4);
    assert_eq!(why(cells, 4), Why::Save(5));
    assert_eq!(why(cells, 2), Why::Ahead);
}

#[test]
fn hints_can_be_played_whenever_its_your_turn() {
    for seed in 0..6 {
        let mut game = Game::new(Settings { level: Level::Medium, ..ONE }, seed);
        let mut moves = 0;
        loop {
            while game.step() {}
            let Some((pit, _)) = game.hint() else { break };
            assert!(game.sow(pit));
            moves += 1;
        }
        assert!(game.over() && moves > 5);
    }
}
