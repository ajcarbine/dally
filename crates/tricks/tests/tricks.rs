use dally_rng::Rng;
use dally_tricks::cards::*;
use dally_tricks::game::YOU;
use dally_tricks::player::exchange;
use dally_tricks::round::{NIL, NO_BID, beats, points};
use dally_tricks::{Act, Game, Kind, Phase, Round, Table, View, simple};

const KINDS: [Kind; 2] = [Kind::Hearts, Kind::Spades];

/// A card from its name, such as "QS".
fn card(name: &str) -> Card {
    let (rank, suit) = name.split_at(name.len() - 1);
    let rank = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"].iter().position(|&r| r == rank).unwrap();
    ("SHCD".find(suit).unwrap() * 13 + rank) as Card
}
fn hand(names: &str) -> Set {
    names.split(' ').map(card).fold(0, |s, c| s | only(c))
}

fn deal(rng: &mut Rng) -> [Set; 4] {
    let mut deck: [Card; 52] = std::array::from_fn(|i| i as Card);
    for i in (1..52).rev() {
        deck.swap(i, rng.below(i + 1));
    }
    std::array::from_fn(|s| set(&deck[s * 13..][..13]))
}

/// Any legal move, for whoever's turn it is.
fn random_act(t: &Table, rng: &mut Rng) -> Act {
    let mut pick = |set: Set| cards(set).nth(rng.below(set.count_ones() as usize)).unwrap();
    match t.phase {
        Phase::Pass => {
            let mut left = t.round.hands[t.turn().unwrap()];
            Act::Pass((0..3).fold(0, |gave, _| {
                let c = only(pick(left));
                left &= !c;
                gave | c
            }))
        }
        Phase::Bid => Act::Bid(rng.below(6) as u8),
        Phase::Play => Act::Play(pick(t.round.legal())),
        _ => Act::Deal,
    }
}

/// You play at random, and the computer players as they do, up to `acts` of your moves.
fn play(game: &mut Game, rng: &mut Rng, acts: usize) {
    for _ in 0..acts {
        while game.step() {}
        if game.table().phase == Phase::Over {
            return;
        }
        assert!(game.act(random_act(game.table(), rng)));
    }
    while game.step() {}
}

/* ---------- Rules ---------- */
#[test]
fn hearts_starts_with_the_two_of_clubs_and_no_points() {
    let hands = [
        hand("2C 3C 4C 5C 6C 7C 8C 9C 10C JC QC KC AC"),
        hand("2H 3H 4H 5H 6H 7H 8H 9H 10H JH QH KH QS"),
        hand("2S 3S 4S 5S 6S 7S 8S 9S 10S JS KS AS AH"),
        hand("2D 3D 4D 5D 6D 7D 8D 9D 10D JD QD KD AD"),
    ];
    let mut r = exchange(hands, [0; 4], 0);
    assert_eq!(r.turn(), 0);
    assert_eq!(r.legal(), hand("2C"));
    r.play(card("2C"));
    // Nothing but points, so any of them will do.
    assert_eq!(r.legal(), hands[1]);
    r.play(card("2H"));
    assert_eq!(r.legal(), hands[2] & !hand("AH"));
}

#[test]
fn hearts_and_spades_have_to_be_broken_before_they_are_led() {
    for (kind, suit) in [(Kind::Hearts, HEARTS), (Kind::Spades, SPADES)] {
        let mut hands = deal(&mut Rng::new(3));
        let mut r = Round::new(kind, hands, 0);
        r.tricks[1] = 1; // past the first trick
        assert_eq!(r.legal(), hands[0] & !all_of(suit));
        r.broken = true;
        assert_eq!(r.legal(), hands[0]);
        // With nothing else, it can be led, and everyone can see why.
        hands[0] = all_of(suit);
        let mut r = Round::new(kind, hands, 0);
        r.tricks[1] = 1;
        assert_eq!(r.legal(), all_of(suit));
        r.play(lowest(all_of(suit)));
        assert!(r.broken);
        assert_eq!(r.voids[0], 0b1111 & !(1 << suit));
    }
}

#[test]
fn the_highest_card_of_the_suit_led_wins_unless_a_spade_trumps_it() {
    assert!(beats(Kind::Hearts, card("AC"), card("KC")));
    assert!(!beats(Kind::Hearts, card("AS"), card("2C")));
    assert!(beats(Kind::Spades, card("2S"), card("AH")));
    assert!(!beats(Kind::Spades, card("AH"), card("KD")));
    assert!(!beats(Kind::Spades, card("2S"), card("3S")));
}

#[test]
fn every_trick_is_followed_and_every_card_played() {
    for seed in 0..200 {
        let mut rng = Rng::new(seed);
        let kind = KINDS[seed as usize % 2];
        let mut r = Round::new(kind, deal(&mut rng), 0);
        if kind == Kind::Hearts {
            r = exchange(r.hands, [0; 4], 0);
        }
        while !r.done() {
            let (seat, legal) = (r.turn(), r.legal());
            assert!(legal != 0 && legal & !r.hands[seat] == 0);
            if r.trick.len > 0 {
                let same = r.hands[seat] & all_of(r.trick.suit());
                assert!(same == 0 || legal == same);
            }
            r.play(cards(legal).nth(rng.below(legal.count_ones() as usize)).unwrap());
        }
        assert_eq!(r.gone(), ALL);
        if kind == Kind::Hearts {
            assert_eq!(r.points.iter().sum::<u8>(), 26);
        }
    }
    assert_eq!(cards(ALL).map(points).sum::<u8>(), 26);
}

#[test]
fn shooting_the_moon_gives_everyone_else_the_points() {
    let mut r = Round::new(Kind::Hearts, [0; 4], 0);
    r.points = [5, 1, 20, 0];
    assert_eq!(r.hearts_result(), [5, 1, 20, 0]);
    r.points = [0, 0, 26, 0];
    assert_eq!(r.hearts_result(), [26, 26, 0, 26]);
}

#[test]
fn spades_hands_are_scored_by_the_bid() {
    let score = |bids: [u8; 4], tricks: [u8; 4]| {
        let mut r = Round::new(Kind::Spades, [0; 4], 0);
        (r.bids, r.tricks) = (bids, tricks);
        (r.spades_result(0), r.spades_result(1))
    };
    assert_eq!(score([4, 3, 3, 2], [5, 2, 3, 3]), ((71, 1), (50, 0)));
    assert_eq!(score([4, 3, 4, 2], [4, 3, 3, 3]), ((-80, 0), (51, 1)));
    // A nil that's made, and one that isn't. The trick it takes doesn't help its partner.
    assert_eq!(score([NIL, 3, 4, 5], [0, 4, 4, 5]), ((140, 0), (81, 1)));
    assert_eq!(score([NIL, 3, 4, 5], [1, 4, 3, 5]), ((-139, 1), (81, 1)));
}

#[test]
fn cards_are_passed_left_right_across_and_then_kept() {
    let mut game = Game::new(Kind::Hearts, false, 5);
    let mut rng = Rng::new(5);
    for to in [1, 3, 2, 0, 1] {
        assert_eq!(game.table().pass_to(), to);
        if to > 0 {
            let before = game.table().round.hands;
            while game.table().phase == Phase::Pass {
                if !game.step() {
                    assert!(game.act(random_act(game.table(), &mut rng)));
                }
            }
            let t = game.table();
            for s in 0..4 {
                let has = t.round.hands[s] | t.round.played[s];
                assert_eq!(has, before[s] & !t.gave[s] | t.gave[(s + 4 - to) % 4]);
            }
        }
        while game.table().phase == Phase::Play {
            if !game.step() {
                assert!(game.act(random_act(game.table(), &mut rng)));
            }
        }
        if game.table().phase == Phase::Over || !game.act(Act::Deal) {
            return;
        }
    }
}

#[test]
fn games_end_at_the_target_and_someone_wins() {
    std::thread::scope(|scope| {
        for seed in 0..4 {
            scope.spawn(move || {
                let kind = KINDS[seed as usize % 2];
                let mut game = Game::new(kind, true, seed);
                let mut rng = Rng::new(seed);
                let mut totals = [0; 4];
                while game.table().phase != Phase::Over {
                    let hand = game.table().hand;
                    while game.table().hand == hand && !matches!(game.table().phase, Phase::Scored | Phase::Over) {
                        // The better player in every seat, so that Spades gets somewhere.
                        if !game.step() {
                            assert!(game.act(game.hint().unwrap()));
                        }
                    }
                    let t = game.table();
                    for s in 0..4 {
                        totals[s] += t.change[s];
                    }
                    assert_eq!(totals, t.scores);
                    assert!(t.bags.iter().all(|&b| b < 10));
                    if t.phase == Phase::Scored {
                        assert_eq!(t.winners(), 0);
                        assert!(t.scores.iter().all(|&s| s < t.target) || kind == Kind::Spades);
                        assert!(!game.act(random_card(&mut rng)));
                        assert!(game.act(Act::Deal));
                    }
                }
                let t = game.table();
                assert_eq!(t.target, if kind == Kind::Hearts { 50 } else { 250 });
                assert!(t.scores.iter().any(|&s| s >= t.target));
                match kind {
                    Kind::Hearts => assert!((0..4).all(|s| (t.winners() >> s & 1 == 1) == (t.scores[s] == *t.scores.iter().min().unwrap()))),
                    Kind::Spades => assert!([0b0101, 0b1010].contains(&t.winners())),
                }
                assert!(!game.step() && game.hint().is_none());
            });
        }
    });
}
fn random_card(rng: &mut Rng) -> Act {
    Act::Play(rng.below(52) as Card)
}

#[test]
fn moves_that_break_the_rules_are_refused() {
    let mut game = Game::new(Kind::Hearts, false, 1);
    let mine = game.table().round.hands[YOU];
    let three: Vec<Card> = cards(mine).take(3).collect();
    assert!(!game.act(Act::Pass(set(&three[..2]))));
    assert!(!game.act(Act::Pass(set(&three[..2]) | only(lowest(ALL & !mine)))));
    assert!(!game.act(Act::Play(three[0])));
    assert!(!game.act(Act::Deal));
    assert!(game.act(Act::Pass(set(&three))));
    while game.step() {}
    let t = game.table();
    for c in 0..=255 {
        if c >= 52 || t.round.legal() & only(c) == 0 {
            assert!(!game.clone().act(Act::Play(c)));
        }
    }

    let mut game = Game::new(Kind::Spades, false, 1);
    assert!(!game.act(Act::Bid(3)), "the computer players on the left bid first");
    while game.step() {}
    assert!(!game.act(Act::Bid(14)));
    assert!(game.act(Act::Bid(13)));
}

/* ---------- Undo, redo, and saving ---------- */
#[test]
fn undo_goes_all_the_way_back_and_redo_returns() {
    for kind in KINDS {
        let mut game = Game::new(kind, false, 9);
        let mut rng = Rng::new(9);
        let mut seen = Vec::new();
        for _ in 0..20 {
            while game.step() {}
            seen.push(*game.table());
            assert!(game.act(random_act(game.table(), &mut rng)));
        }
        while game.step() {}
        let end = *game.table();
        for before in seen.iter().rev() {
            assert!(game.undo());
            assert_eq!(game.table(), before);
        }
        assert!(!game.can_undo() && !game.undo());
        for after in seen[1..].iter().chain([&end]) {
            assert!(game.redo());
            assert_eq!(game.table(), after);
        }
        assert!(!game.can_redo() && !game.redo());
        assert!(game.restart());
        assert_eq!(game.table(), &seen[0]);
        assert!(game.redo());
        // Something new leaves nothing to redo.
        while game.step() {}
        assert!(game.act(random_act(game.table(), &mut rng)));
        assert!(!game.can_redo());
    }
}

#[test]
fn undo_in_the_middle_of_the_others_turns_loses_nothing() {
    let mut game = Game::new(Kind::Spades, false, 4);
    while game.step() {}
    let before = *game.table();
    game.act(Act::Bid(3));
    game.step(); // one of them, with more to come
    let partway = *game.table();
    assert!(game.undo());
    assert_eq!(game.table(), &before);
    assert!(game.redo());
    assert_eq!(game.table(), &partway);
}

#[test]
fn saves_restore_the_game_and_its_history() {
    for kind in KINDS {
        for moves in [0, 1, 7, 16] {
            let mut game = Game::new(kind, moves % 2 == 1, 7);
            play(&mut game, &mut Rng::new(7), moves);
            if moves > 4 {
                game.undo();
                game.undo();
            }
            let saved = game.save();
            let mut loaded = Game::load(&saved).expect("a good save");
            assert_eq!(loaded.save(), saved);
            assert_eq!(loaded.table(), game.table());
            assert_eq!(loaded.short(), game.short());
            while game.redo() {
                assert!(loaded.redo());
                assert_eq!(loaded.table(), game.table());
            }
            while game.undo() {
                assert!(loaded.undo());
                assert_eq!(loaded.table(), game.table());
            }
        }
    }
}

#[test]
fn damaged_saves_are_refused_or_still_legal() {
    let mut game = Game::new(Kind::Hearts, false, 2);
    play(&mut game, &mut Rng::new(2), 6);
    let saved = game.save();
    for cut in 0..saved.len() {
        assert!(Game::load(&saved[..cut]).is_none_or(|g| g.table().phase != Phase::Over));
    }
    let mut rng = Rng::new(8);
    for _ in 0..500 {
        let mut bad = saved.clone();
        let at = rng.below(bad.len());
        bad[at] = rng.below(256) as u8;
        // Never a panic, and never a table that couldn't happen.
        if let Some(g) = Game::load(&bad) {
            let r = &g.table().round;
            assert_eq!(r.gone().count_ones() + r.hands.iter().map(|h| h.count_ones()).sum::<u32>(), 52);
        }
    }
}

/* ---------- The computer players ---------- */
#[test]
fn imagined_deals_fit_what_has_been_seen() {
    for seed in 0..60 {
        let mut rng = Rng::new(seed);
        let kind = KINDS[seed as usize % 2];
        let mut r = Round::new(kind, deal(&mut rng), 0);
        let mut gave = [0; 4];
        if kind == Kind::Hearts {
            gave = r.hands.map(simple::pass);
            r = exchange(r.hands, gave, 1);
        } else {
            r.bids = r.hands.map(simple::bid);
        }
        while !r.done() {
            let seat = r.turn();
            let passed = (kind == Kind::Hearts).then_some(((seat + 1) % 4, gave[seat]));
            let view = View::new(seat, &r, passed, [0; 4], 100);
            for _ in 0..5 {
                let d = view.imagine(&mut rng);
                assert_eq!(d.hands[seat], r.hands[seat]);
                assert_eq!(d.hands.iter().fold(0, |a, h| a | h), ALL & !r.gone());
                for s in 0..4 {
                    assert_eq!(d.hands[s].count_ones(), r.hands[s].count_ones());
                    for suit in 0..4 {
                        assert!(r.voids[s] & 1 << suit == 0 || d.hands[s] & all_of(suit) == 0);
                    }
                }
                if let Some((to, cards)) = passed {
                    assert_eq!(d.hands[to] & cards, r.hands[to] & cards, "it knows who has what it passed");
                }
            }
            let legal = r.legal();
            r.play(cards(legal).nth(rng.below(legal.count_ones() as usize)).unwrap());
        }
    }
}

/// The heart of being fair. Swap around all the cards a seat can't see, and
/// what it sees and what it does both stay the same.
#[test]
fn computer_players_use_only_what_they_could_know() {
    for seed in 0..12 {
        let mut game = Game::new(KINDS[seed as usize % 2], false, seed);
        let mut rng = Rng::new(seed);
        let mut different = 0;
        while game.table().phase != Phase::Scored {
            let t = *game.table();
            let Some(seat) = t.turn() else { break };
            let view = t.view(seat);
            let gave = (t.phase == Phase::Play && t.pass_to() > 0).then(|| ((seat + t.pass_to()) % 4, t.gave[seat]));
            let other = view.imagine(&mut rng);
            different += (other.hands != t.round.hands) as u32;
            let same = View::new(seat, &other, gave, t.scores, t.target);
            assert_eq!(same, view);
            match t.phase {
                Phase::Pass => assert_eq!(same.pass(t.pass_to()), view.pass(t.pass_to())),
                Phase::Bid => assert_eq!(same.bid(), view.bid()),
                _ => assert_eq!(same.card(), view.card()),
            }
            if !game.step() {
                assert!(game.act(random_act(&t, &mut rng)));
            }
        }
        assert!(different > 30, "the hidden cards did change");
    }
}

/// Average over many hands, spread over the cores.
fn average(hands: usize, play: impl Fn(usize) -> i32 + Sync) -> f64 {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let play = &play;
    let sum: i32 = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..cores).map(|core| scope.spawn(move || (core..hands).step_by(cores).map(play).sum::<i32>())).collect();
        threads.into_iter().map(|t| t.join().unwrap()).sum()
    });
    f64::from(sum) / hands as f64
}

#[test]
fn computer_players_beat_simple_ones_at_hearts() {
    let points = average(240, |n| {
        let me = n % 4;
        let hands = deal(&mut Rng::new(n as u64));
        let mut gave = hands.map(simple::pass);
        gave[me] = View::new(me, &Round::new(Kind::Hearts, hands, 0), None, [0; 4], 100).pass(1);
        let mut r = exchange(hands, gave, 1);
        while !r.done() {
            let view = View::new(me, &r, Some(((me + 1) % 4, gave[me])), [0; 4], 100);
            let c = if r.turn() == me { view.card() } else { simple::card(&r) };
            r.play(c);
        }
        r.hearts_result()[me]
    });
    // Four equal players would take 6.5 each, or a little more with moons.
    assert!(points < 5.5, "took {points:.2} points a hand");
}

#[test]
fn computer_partners_beat_simple_ones_at_spades() {
    let ahead = average(240, |n| {
        let side = n % 2;
        let mut r = Round::new(Kind::Spades, deal(&mut Rng::new(n as u64)), n / 2 % 4);
        for i in 0..4 {
            let s = (n / 2 + i) % 4;
            assert_eq!(r.bids[s], NO_BID);
            r.bids[s] = if s % 2 == side { View::new(s, &r, None, [0; 4], 500).bid() } else { simple::bid(r.hands[s]) };
        }
        while !r.done() {
            let s = r.turn();
            let c = if s % 2 == side { View::new(s, &r, None, [0; 4], 500).card() } else { simple::card(&r) };
            r.play(c);
        }
        let score = |side| {
            let (score, extra) = r.spades_result(side);
            score - 10 * i32::from(extra)
        };
        score(side) - score(1 - side)
    });
    assert!(ahead > 15.0, "finished {ahead:.1} a hand ahead");
}
