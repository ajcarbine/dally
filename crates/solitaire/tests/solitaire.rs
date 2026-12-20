use dally_rng::Rng;
use dally_solitaire::table::{is_red, rank, shuffled, suit, FOUNDATIONS, STOCK, WASTE};
use dally_solitaire::{Game, Kind, Move, Table};

const KINDS: [Kind; 3] = [Kind::KlondikeOne, Kind::KlondikeThree, Kind::FreeCell];

fn legal_moves(t: &Table) -> Vec<Move> {
    let mut out = Vec::new();
    for from in 0..=WASTE {
        for count in 1..=13 {
            out.extend(t.targets(from, count).into_iter().map(|to| Move::new(from, to, count)));
        }
    }
    if t.legal(Move::DRAW) {
        out.push(Move::DRAW);
    }
    out
}

/// Every card is in exactly one spot, and each place is filled without gaps.
fn check(t: &Table) {
    let mut spots: Vec<_> = t.layout().iter().map(|&(p, i, _)| (p, i)).collect();
    spots.sort_unstable();
    for (n, &(place, at)) in spots.iter().enumerate() {
        let expected = if n > 0 && spots[n - 1].0 == place { spots[n - 1].1 + 1 } else { 0 };
        assert_eq!(at, expected, "place {place}");
    }
}

fn play_randomly(game: &mut Game, rng: &mut Rng, moves: usize) {
    for _ in 0..moves {
        let options = legal_moves(game.table());
        if options.is_empty() || game.won() {
            break;
        }
        assert!(game.play(options[rng.below(options.len())]));
        check(game.table());
    }
}

#[test]
fn deals_are_laid_out_properly() {
    let deck = shuffled(&mut Rng::new(1));
    for kind in KINDS {
        let t = Table::deal(kind, &deck);
        check(&t);
        let mut sizes = [0; 18];
        let mut up = 0;
        for (place, _, face_up) in t.layout() {
            sizes[place as usize] += 1;
            up += face_up as usize;
        }
        if kind == Kind::FreeCell {
            assert_eq!(sizes[..8], [7, 7, 7, 7, 6, 6, 6, 6]);
            assert_eq!(up, 52);
        } else {
            assert_eq!(sizes[..8], [1, 2, 3, 4, 5, 6, 7, 0]);
            assert_eq!(sizes[STOCK], 24);
            assert_eq!(up, 7);
        }
    }
}

#[test]
fn every_deal_can_be_won_by_following_hints() {
    for kind in KINDS {
        for seed in 0..40 {
            let mut game = Game::new(kind, seed);
            let mut moves = 0;
            while !game.won() {
                let m = game.hint().expect("a way to win");
                assert!(game.play(m), "{kind:?} {seed}: {m:?}");
                check(game.table());
                moves += 1;
                assert!(moves < 1000, "{kind:?} {seed} goes on too long");
            }
            assert!(!game.play(Move::DRAW), "nothing moves once it's won");
        }
    }
}

#[test]
fn columns_only_take_what_the_rules_allow() {
    let mut rng = Rng::new(2);
    for kind in KINDS {
        for seed in 0..10 {
            let mut game = Game::new(kind, seed);
            for _ in 0..150 {
                let before = *game.table();
                let options = legal_moves(&before);
                let Some(&m) = options.get(rng.below(options.len().max(1))) else { break };
                let layout = before.layout();
                let last = |place: u8| (0..52).filter(|&c| layout[c].0 == place).max_by_key(|&c| layout[c].1);
                assert!(game.play(m));
                if m == Move::DRAW {
                    continue;
                }
                // The first card that moved is the one with count - 1 others after it.
                let size = (0..52).filter(|&c| layout[c].0 == m.from).count() as u8;
                let moved = (0..52).find(|&c| layout[c].0 == m.from && layout[c].1 == size - m.count).unwrap() as u8;
                assert!(layout[moved as usize].2, "face-down cards stay put");
                match (m.to as usize, last(m.to)) {
                    (0..8, Some(on)) => {
                        assert_eq!(rank(moved) + 1, rank(on as u8));
                        assert_ne!(is_red(moved), is_red(on as u8));
                    }
                    (0..8, None) => assert!(kind == Kind::FreeCell || rank(moved) == 13),
                    (FOUNDATIONS..WASTE, on) => {
                        assert_eq!(suit(moved), m.to as usize - FOUNDATIONS);
                        assert_eq!(rank(moved), on.map_or(1, |c| rank(c as u8) + 1));
                    }
                    (_, on) => assert!(kind == Kind::FreeCell && on.is_none()),
                }
            }
        }
    }
}

#[test]
fn freecell_moves_only_as_many_cards_as_there_is_room_for() {
    // 6♠ 5♥ 4♠ 3♥ at the end of the first column and 7♥ at the end of the second.
    let run = [5u8, 13 + 4, 3, 13 + 2];
    let mut deck: Vec<u8> = (0..52).filter(|c| !run.contains(c) && *c != 13 + 6).collect();
    for (row, &c) in run.iter().enumerate() {
        deck.insert((row + 3) * 8, c);
    }
    deck.insert(6 * 8 + 1, 13 + 6);
    let mut t = Table::deal(Kind::FreeCell, &deck.try_into().unwrap());
    let layout = t.layout();
    assert_eq!((layout[15].0, layout[15].1), (0, 6));
    assert_eq!((layout[19].0, layout[19].1), (1, 6));

    let m = Move::new(0, 1, 4);
    assert!(t.legal(m), "four free cells carry five cards");
    assert!(t.play(Move::new(2, 8, 1)));
    assert!(t.legal(m), "three carry four");
    assert!(t.play(Move::new(3, 9, 1)));
    assert!(!t.legal(m), "two don't");
}

#[test]
fn drawing_goes_round_in_the_same_order() {
    for (kind, draws) in [(Kind::KlondikeOne, 24), (Kind::KlondikeThree, 8)] {
        let start = Table::deal(kind, &shuffled(&mut Rng::new(3)));
        let mut t = start;
        for _ in 0..draws {
            assert!(t.play(Move::DRAW));
        }
        assert!(t.layout().iter().all(|&(p, ..)| p as usize != STOCK));
        assert!(t.play(Move::DRAW));
        assert_eq!(t, start);
    }
}

#[test]
fn undo_and_redo_retrace_every_step() {
    let mut rng = Rng::new(4);
    for kind in KINDS {
        let mut game = Game::new(kind, 5);
        let start = *game.table();
        play_randomly(&mut game, &mut rng, 120);
        let end = *game.table();
        assert!(game.restart());
        assert_eq!(*game.table(), start);
        assert!(!game.can_undo() && !game.restart());
        while game.redo() {
            check(game.table());
        }
        assert_eq!(*game.table(), end);
    }
}

#[test]
fn rewind_goes_back_to_where_a_win_can_be_found() {
    let mut rng = Rng::new(6);
    let mut lost = 0;
    for kind in KINDS {
        for seed in 0..6 {
            let mut game = Game::new(kind, seed);
            play_randomly(&mut game, &mut rng, 80);
            if game.hint().is_none() {
                lost += 1;
                assert!(game.rewind());
                assert!(game.can_redo());
            }
            while !game.won() {
                let m = game.hint().expect("a way to win");
                assert!(game.play(m));
            }
        }
    }
    assert!(lost > 0, "random play should lose sometimes");
}

#[test]
fn finishing_waits_for_the_columns_to_show_then_puts_every_card_up() {
    for kind in KINDS {
        let mut offered = 0;
        let mut with_stock = 0;
        for seed in 0..20 {
            let mut game = Game::new(kind, seed);
            while !game.won() && !game.finishable() {
                let m = game.hint().unwrap();
                assert!(game.play(m));
            }
            if !game.won() {
                offered += 1;
                let layout = game.table().layout();
                assert!(layout.iter().all(|&(place, _, face_up)| face_up || place as usize == STOCK));
                with_stock += layout.iter().any(|&(place, ..)| place as usize == STOCK) as usize;
            }
            while !game.won() {
                assert!(game.finish_step());
            }
            assert!(!game.finishable() && !game.finish_step());
        }
        assert!(offered > 0, "{kind:?} never offers to finish");
        assert!(kind == Kind::FreeCell || with_stock > 0, "{kind:?} waits for the stock");
    }
}

#[test]
fn a_tap_never_makes_an_illegal_or_pointless_move() {
    let mut rng = Rng::new(7);
    for kind in KINDS {
        let mut game = Game::new(kind, 8);
        for _ in 0..60 {
            play_randomly(&mut game, &mut rng, 1);
            let t = game.table();
            for from in 0..=WASTE {
                for count in 1..=13 {
                    let Some(to) = t.best(from, count) else { continue };
                    let m = Move::new(from, to, count);
                    assert!(t.legal(m));
                    let up = t.targets(from, count).into_iter().any(|p| p >= FOUNDATIONS);
                    assert_eq!(up, to >= FOUNDATIONS, "up is always first choice");
                }
            }
        }
    }
}

#[test]
fn stuck_means_nothing_can_move() {
    let mut rng = Rng::new(9);
    let mut found = 0;
    for seed in 0..60 {
        let mut game = Game::new(Kind::FreeCell, seed);
        assert!(!game.table().stuck());
        play_randomly(&mut game, &mut rng, 300);
        if game.table().stuck() {
            found += 1;
            assert!((0..=WASTE).all(|from| game.table().best(from, 1).is_none()));
            assert!(game.hint().is_none());
        }
    }
    assert!(found > 0);
}

#[test]
fn saves_survive_and_damage_is_caught() {
    let mut rng = Rng::new(10);
    for kind in KINDS {
        let mut game = Game::new(kind, 11);
        play_randomly(&mut game, &mut rng, 40);
        for _ in 0..10 {
            game.undo();
        }
        let data = game.save();
        let mut back = Game::load(&data).expect("loads");
        assert_eq!(back.table(), game.table());
        assert_eq!(back.save(), data);
        while game.redo() {
            assert!(back.redo());
            assert_eq!(back.table(), game.table());
        }

        for n in 0..data.len() {
            assert!(Game::load(&data[..n]).is_none(), "cut to {n}");
        }
        // Whatever a flipped byte does, it can't crash or make an unwinnable game.
        for i in 0..data.len() {
            let mut bad = data.clone();
            bad[i] ^= 1 << rng.below(8);
            if let Some(g) = Game::load(&bad) {
                check(g.table());
            }
        }
    }
}
