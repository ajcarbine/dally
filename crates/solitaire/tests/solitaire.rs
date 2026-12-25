use dally_rng::Rng;
use dally_solitaire::table::{is_red, rank, shuffled, suit, Card, AWAY, FOUNDATIONS, SPOTS, STOCK, WASTE};
use dally_solitaire::{Game, Kind, Move, Table};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// The games with columns, and those where cards are cleared from a spread.
const COLUMNS: [Kind; 4] = [Kind::KlondikeOne, Kind::KlondikeThree, Kind::FreeCell, Kind::Yukon];
const SPREADS: [Kind; 3] = [Kind::Golf, Kind::TriPeaks, Kind::Pyramid];
const SPIDERS: [Kind; 3] = [Kind::SpiderOne, Kind::SpiderTwo, Kind::SpiderFour];

/// Every place there is, and the most cards that could be moved from one.
const PLACES: usize = SPOTS + 35;
const MOST: usize = 52;

fn legal_moves(t: &Table) -> Vec<Move> {
    let mut out = Vec::new();
    for from in 0..PLACES {
        for count in 1..=MOST {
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

/// Finding ways to win takes a while, so check the games side by side.
fn side_by_side(kinds: &[Kind], check: impl Fn(Kind) + Sync) {
    let check = &check;
    thread::scope(|s| kinds.iter().for_each(|&kind| drop(s.spawn(move || check(kind)))));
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
    let deck = shuffled(Kind::KlondikeOne, &mut Rng::new(1));
    for kind in COLUMNS {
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
        } else if kind == Kind::Yukon {
            assert_eq!(sizes[..8], [1, 6, 7, 8, 9, 10, 11, 0]);
            assert_eq!(up, 31);
        } else {
            assert_eq!(sizes[..8], [1, 2, 3, 4, 5, 6, 7, 0]);
            assert_eq!(sizes[STOCK], 24);
            assert_eq!(up, 7);
        }
    }
    for (kind, dealt, free, waste) in [(Kind::Golf, 35, 7, 1), (Kind::TriPeaks, 28, 10, 1), (Kind::Pyramid, 28, 7, 0)] {
        let t = Table::deal(kind, &deck);
        check(&t);
        let count = |from: usize, to: usize| t.layout().iter().filter(|c| (from..to).contains(&(c.0 as usize))).count();
        assert_eq!(count(SPOTS, PLACES), dealt);
        assert_eq!(count(WASTE, STOCK), waste);
        assert_eq!(count(STOCK, AWAY), 52 - dealt - waste);
        // Only the bottom row is free.
        let open: Vec<usize> = (0..PLACES).filter(|&p| t.free(p)).collect();
        assert_eq!(open, (SPOTS + dealt - free..SPOTS + dealt).collect::<Vec<_>>());
    }
}

#[test]
fn every_deal_can_be_won_by_following_hints() {
    side_by_side(&Kind::ALL, |kind| {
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
    });
}

#[test]
fn columns_only_take_what_the_rules_allow() {
    let mut rng = Rng::new(2);
    for kind in COLUMNS {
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
    let mut t = Table::deal(Kind::FreeCell, &deck);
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
        let start = Table::deal(kind, &shuffled(kind, &mut Rng::new(3)));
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
    for kind in Kind::ALL {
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
    let lost = AtomicUsize::new(0);
    side_by_side(&Kind::ALL, |kind| {
        let mut rng = Rng::new(6);
        for seed in 0..6 {
            let mut game = Game::new(kind, seed);
            play_randomly(&mut game, &mut rng, 80);
            if !game.won() && game.hint().is_none() {
                lost.fetch_add(1, Ordering::Relaxed);
                assert!(game.rewind());
                assert!(game.can_redo());
            }
            while !game.won() {
                let m = game.hint().expect("a way to win");
                assert!(game.play(m));
            }
        }
    });
    assert!(lost.into_inner() > 0, "random play should lose sometimes");
}

#[test]
fn finishing_waits_for_the_columns_to_show_then_puts_every_card_up() {
    for kind in COLUMNS {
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
        assert!(matches!(kind, Kind::FreeCell | Kind::Yukon) || with_stock > 0, "{kind:?} waits for the stock");
    }
}

#[test]
fn a_tap_never_makes_an_illegal_or_pointless_move() {
    let mut rng = Rng::new(7);
    for kind in COLUMNS {
        let mut game = Game::new(kind, 8);
        for _ in 0..60 {
            play_randomly(&mut game, &mut rng, 1);
            let t = game.table();
            for from in 0..PLACES {
                for count in 1..=MOST {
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
    for kind in Kind::ALL {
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

/// Every spot, with the row and column of its left edge, in halves of a card.
fn shape(kind: Kind) -> Vec<(i32, i32)> {
    let row = |r: i32, at: &[i32]| at.iter().map(|&x| (r, x)).collect::<Vec<_>>();
    match kind {
        Kind::Golf => (0..5).flat_map(|r| (0..7).map(move |c| (r, c * 2))).collect(),
        Kind::TriPeaks => [
            row(0, &[3, 9, 15]),
            row(1, &[2, 4, 8, 10, 14, 16]),
            row(2, &[1, 3, 5, 7, 9, 11, 13, 15, 17]),
            row(3, &[0, 2, 4, 6, 8, 10, 12, 14, 16, 18]),
        ]
        .concat(),
        _ => (0..7).flat_map(|r| (0..=r).map(move |c| (r, c * 2 - r))).collect(),
    }
}

#[test]
fn a_card_is_free_once_nothing_overlaps_it() {
    let mut rng = Rng::new(12);
    for kind in SPREADS {
        let shape = shape(kind);
        for seed in 0..20 {
            let mut game = Game::new(kind, seed);
            for _ in 0..60 {
                let t = game.table();
                let mut there = vec![false; shape.len()];
                for (place, ..) in t.layout() {
                    if place as usize >= SPOTS {
                        there[place as usize - SPOTS] = true;
                    }
                }
                for (i, &(row, x)) in shape.iter().enumerate() {
                    let covered = (0..shape.len()).any(|j| there[j] && shape[j].0 == row + 1 && (shape[j].1 - x).abs() < 2);
                    assert_eq!(t.free(SPOTS + i), there[i] && !covered, "{kind:?} spot {i}");
                }
                play_randomly(&mut game, &mut rng, 1);
            }
        }
    }
}

#[test]
fn spreads_only_clear_what_the_rules_allow() {
    let mut rng = Rng::new(13);
    let mut round_the_corner = 0;
    for kind in SPREADS {
        for seed in 0..40 {
            let mut game = Game::new(kind, seed);
            for _ in 0..80 {
                let before = game.table().layout();
                let options = legal_moves(game.table());
                let Some(&m) = options.get(rng.below(options.len().max(1))) else { break };
                let top = |place: u8| (0..52).filter(|&c| before[c].0 == place).max_by_key(|&c| before[c].1).map(|c| rank(c as u8));
                if !game.play(m) {
                    assert!(game.won());
                    break;
                }
                if m == Move::DRAW {
                    continue;
                }
                let card = top(m.from).unwrap();
                if kind == Kind::Pyramid {
                    assert_eq!(card + if m.to as usize == AWAY { 0 } else { top(m.to).unwrap() }, 13);
                    continue;
                }
                assert_eq!(m.to as usize, WASTE);
                let apart = card.abs_diff(top(m.to).unwrap());
                round_the_corner += (apart == 12) as usize;
                assert!(apart == 1 || (apart == 12 && kind == Kind::TriPeaks));
            }
        }
    }
    assert!(round_the_corner > 0);
}

#[test]
fn golf_and_tripeaks_go_through_the_stock_once_and_pyramid_as_often_as_you_like() {
    let deck = shuffled(Kind::Golf, &mut Rng::new(14));
    for (kind, draws) in [(Kind::Golf, 16), (Kind::TriPeaks, 23)] {
        let mut t = Table::deal(kind, &deck);
        for _ in 0..draws {
            assert!(t.play(Move::DRAW));
        }
        assert!(!t.play(Move::DRAW));
    }
    let start = Table::deal(Kind::Pyramid, &deck);
    let mut t = start;
    for _ in 0..3 {
        for _ in 0..24 {
            assert!(t.play(Move::DRAW));
            assert!(t.free(WASTE));
        }
        assert!(t.play(Move::DRAW));
        assert_eq!(t, start);
    }
}

#[test]
fn yukon_moves_any_face_up_card_with_all_that_is_on_it() {
    // A column ends 7♥ 2♣ 9♦, and another ends 8♠. The seven goes, and takes the others along.
    let picked = [13 + 6u8, 26 + 1, 39 + 8, 7];
    let mut deck: Vec<u8> = (0..52).filter(|c| !picked.contains(c)).collect();
    deck.splice(4..4, picked[..3].iter().copied());
    deck.insert(1 + 6 + 6, picked[3]);
    let mut t = Table::deal(Kind::Yukon, &deck);
    let at = |t: &Table, c: u8| (t.layout()[c as usize].0, t.layout()[c as usize].1);
    assert_eq!((at(&t, picked[0]), at(&t, picked[2]), at(&t, picked[3])), ((1, 3), (1, 5), (2, 6)));
    assert!(t.play(Move::new(1, 2, 3)));
    assert_eq!((at(&t, picked[0]), at(&t, picked[1]), at(&t, picked[2])), ((2, 7), (2, 8), (2, 9)));
}

#[test]
fn a_pair_is_the_same_either_way_round() {
    for seed in 0..20 {
        let mut game = Game::new(Kind::Pyramid, seed);
        while !game.won() {
            let m = game.hint().expect("a way to win");
            let turned = Move { from: m.to, to: m.from, count: m.count };
            let pair = m != Move::DRAW && m.to as usize != AWAY;
            let mut other = game.clone();
            assert!(game.play(m));
            if pair {
                assert!(other.play(turned));
                assert_eq!(other.table(), game.table());
            }
        }
    }
}

/// The cards in each place in Spider, bottom first, as suit and rank, and whether they're face up.
fn piles(t: &Table) -> Vec<Vec<(usize, u8, bool)>> {
    let suits = match t.kind() {
        Kind::SpiderOne => 1,
        Kind::SpiderTwo => 2,
        _ => 4,
    };
    let layout = t.layout();
    assert_eq!(layout.len(), 104);
    let mut cards: Vec<usize> = (0..104).collect();
    cards.sort_by_key(|&c| layout[c].1);
    let mut out = vec![Vec::new(); STOCK + 1];
    for c in cards {
        out[layout[c].0 as usize].push((c / 13 % suits, rank(c as u8), layout[c].2));
    }
    out
}

/// A deck for Spider with four suits that leaves these cards, by suit and rank, at the ends of the columns.
fn ending_in(ends: [(u8, u8); 10]) -> Vec<Card> {
    let mut deck: Vec<Card> = (0..104).collect();
    let mut end = 0;
    for (col, (suit, r)) in ends.into_iter().enumerate() {
        end += if col < 4 { 6 } else { 5 };
        let used: Vec<Card> = ends[..col].iter().enumerate().map(|(i, _)| deck[if i < 4 { i * 6 + 5 } else { 28 + (i - 4) * 5 }]).collect();
        let at = deck.iter().position(|&c| c / 13 % 4 == suit && rank(c) == r && !used.contains(&c)).unwrap();
        deck.swap(at, end - 1);
    }
    deck
}

#[test]
fn spider_is_dealt_from_two_decks_with_as_many_suits_as_asked() {
    for (kind, suits) in SPIDERS.into_iter().zip([1, 2, 4]) {
        let t = Table::deal(kind, &shuffled(kind, &mut Rng::new(15)));
        let piles = piles(&t);
        let sizes: Vec<usize> = piles.iter().map(Vec::len).collect();
        assert_eq!(sizes[..10], [6, 6, 6, 6, 5, 5, 5, 5, 5, 5]);
        assert_eq!(sizes[STOCK], 50);
        for column in &piles[..10] {
            assert!(column.iter().rev().enumerate().all(|(i, card)| card.2 == (i == 0)));
        }
        for suit in 0..4 {
            for r in 1..=13 {
                let copies = piles.iter().flatten().filter(|c| (c.0, c.1) == (suit, r)).count();
                assert_eq!(copies, if suit < suits { 8 / suits } else { 0 });
            }
        }
    }
}

/// Cards land on one that's a rank higher, and only move together in one suit.
/// Runs from king to ace go away at once, and dealing puts a card on each column.
#[test]
fn spider_only_allows_what_the_rules_do() {
    let [finished, mixed, refused] = [(); 3].map(|_| AtomicUsize::new(0));
    let add = |to: &AtomicUsize, n: usize| to.fetch_add(n, Ordering::Relaxed);
    side_by_side(&SPIDERS, |kind| {
        let mut rng = Rng::new(16);
        for seed in 0..12 {
            let mut game = Game::new(kind, seed);
            for n in 0..150 {
                // Mostly play well, or no run would ever be finished.
                if game.hint().is_none() {
                    assert!(game.rewind());
                }
                let before = piles(game.table());
                let options = legal_moves(game.table());
                let m = if n % 8 > 0 { game.hint() } else { None };
                let Some(m) = m.or_else(|| options.get(rng.below(options.len().max(1))).copied()) else { break };
                assert!(options.contains(&m));
                let empty = before[..10].iter().any(Vec::is_empty);
                if !before[STOCK].is_empty() && empty {
                    add(&refused, 1);
                    let few = before[..10].iter().map(Vec::len).sum::<usize>() < 10;
                    assert_eq!(options.contains(&Move::DRAW), few, "every column needs a card first");
                }
                assert!(game.play(m));
                check(game.table());
                let after = piles(game.table());
                let gone = after[FOUNDATIONS].len() - before[FOUNDATIONS].len();
                assert_eq!(gone % 13, 0);
                add(&finished, gone / 13);
                for run in after[FOUNDATIONS].chunks(13) {
                    assert!(run.iter().enumerate().all(|(i, c)| (c.0, c.1 as usize) == (run[0].0, i + 1)));
                }
                for column in &after[..10] {
                    assert!(column.last().is_none_or(|c| c.2), "the last card is always face up");
                    let run = column.windows(2).rev().take_while(|w| w[0].2 && w[0].0 == w[1].0 && w[0].1 == w[1].1 + 1).count();
                    assert!(run < 12, "a finished run stays on the table");
                }
                if m == Move::DRAW {
                    assert_eq!(after[STOCK].len() + 10, before[STOCK].len());
                } else {
                    let from = &before[m.from as usize];
                    let moved = &from[from.len() - m.count as usize..];
                    assert!(moved.iter().all(|c| c.2 && c.0 == moved[0].0));
                    assert!(moved.windows(2).all(|w| w[0].1 == w[1].1 + 1));
                    if let Some(on) = before[m.to as usize].last() {
                        assert_eq!(on.1, moved[0].1 + 1);
                        add(&mixed, (on.0 != moved[0].0) as usize);
                    }
                }
                if game.won() {
                    break;
                }
            }
        }
    });
    let counts = [finished, mixed, refused].map(AtomicUsize::into_inner);
    assert!(counts[0] > 50 && counts[1] > 50 && counts[2] > 5, "{counts:?}");
}

#[test]
fn a_tap_in_spider_prefers_the_same_suit_then_another_then_an_empty_column() {
    let kings = [(0, 13), (0, 13), (1, 13), (1, 13), (2, 13), (2, 13), (3, 13)];
    let [a, b, c, d, e, f, g] = kings;
    let t = Table::deal(Kind::SpiderFour, &ending_in([(0, 5), (1, 6), (0, 6), a, b, c, d, e, f, g]));
    assert_eq!(t.targets(0, 1), [1, 2]);
    assert_eq!(t.best(0, 1), Some(2));

    let mut rng = Rng::new(17);
    for kind in SPIDERS {
        let mut game = Game::new(kind, 18);
        for _ in 0..80 {
            play_randomly(&mut game, &mut rng, 1);
            let t = game.table();
            for from in 0..PLACES {
                for count in 1..=MOST {
                    let Some(to) = t.best(from, count) else { continue };
                    assert!(t.legal(Move::new(from, to, count)));
                    let sizes: Vec<usize> = piles(t)[..10].iter().map(Vec::len).collect();
                    assert!(sizes[to] > 0 || sizes[from] > count, "moving a whole column to an empty one does nothing");
                    let onto_a_card = t.targets(from, count).into_iter().any(|p| sizes[p] > 0);
                    assert_eq!(sizes[to] > 0, onto_a_card);
                }
            }
        }
    }
}

#[test]
fn finishing_spider_waits_for_the_stock_and_face_down_cards() {
    for kind in SPIDERS {
        let mut left = 0;
        for seed in 0..20 {
            let mut game = Game::new(kind, seed);
            while !game.won() && !game.finishable() {
                let m = game.hint().unwrap();
                assert!(game.play(m));
            }
            if !game.won() {
                assert!(game.table().layout().iter().all(|&(place, _, up)| up && place as usize != STOCK));
            }
            while !game.won() {
                left += 1;
                assert!(game.finish_step());
                check(game.table());
            }
        }
        assert!(left > 60, "{kind:?} hardly ever offers to finish");
    }
}
