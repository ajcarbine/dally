use dally_windfall::board::{center, exists, neighbors, row_len, CELLS, ROW_HEIGHT};
use dally_windfall::{Board, Game, LIMIT, ROWS, WIDTH};
use dally_rng::Rng;

fn angles() -> impl Iterator<Item = f64> {
    (-160..=160).map(|k| k as f64 / 160.0 * LIMIT)
}

fn board(rows: &[&str]) -> Board {
    let mut b = Board([0; CELLS]);
    for (r, row) in rows.iter().enumerate() {
        for (c, k) in row.bytes().enumerate() {
            b.0[r * WIDTH + c] = if k == b'.' { 0 } else { k - b'0' };
        }
    }
    b
}

#[test]
fn neighbors_are_one_bubble_away() {
    for a in (0..CELLS).filter(|&c| exists(c)) {
        for b in (0..CELLS).filter(|&c| exists(c) && c != a) {
            let ((ax, ay), (bx, by)) = (center(a), center(b));
            let touching = (ax - bx).hypot(ay - by) < 1.01;
            assert_eq!(neighbors(a).any(|c| c == b), touching, "{a} and {b}");
        }
    }
}

#[test]
fn an_empty_board_is_crossed_to_the_ceiling() {
    let b = board(&[]);
    let up = b.trace(0.0, 0, 0.7);
    assert_eq!(up.path.len(), 2);
    assert!(up.path[1].1 == 0.5 && up.cell.is_some_and(|c| c < WIDTH));
    for d in angles() {
        let t = b.trace(d, 0, 0.7);
        assert!(t.path.iter().all(|p| (0.349..=9.651).contains(&p.0)), "{d}: left the board");
        assert!(t.path.windows(2).all(|w| w[1].1 < w[0].1), "{d}: went back down");
        // It bounces at the angle it came in, so the slope never changes.
        let slope = |w: &[(f64, f64)]| ((w[1].0 - w[0].0) / (w[1].1 - w[0].1)).abs();
        assert!(t.path.windows(2).all(|w| (slope(w) - d.to_radians().tan().abs()).abs() < 1e-6));
    }
    assert_eq!(b.trace(f64::NAN, 0, 0.7), up);
    assert_eq!(b.trace(500.0, 0, 0.7), b.trace(LIMIT, 0, 0.7));
}

#[test]
fn shots_land_beside_what_they_touch() {
    for seed in 0..30 {
        let g = Game::new((seed % 3) as u8, seed);
        for d in angles() {
            let t = g.aim(d).0;
            let cell = t.cell.expect("a new board has room");
            assert!(exists(cell) && g.board().0[cell] == 0);
            assert!(cell < WIDTH || neighbors(cell).any(|c| g.board().0[c] != 0));
            let ((x, y), (cx, cy)) = (*t.path.last().unwrap(), center(cell));
            assert!((x - cx).hypot(y - cy) < 0.75, "seed {seed}, {d}: jumped");
        }
    }
}

/// The gap between two bubbles with one cell's width of room can be shot
/// through at every level, with less room for error on the harder ones.
#[test]
fn shots_fit_through_a_one_bubble_gap() {
    let b = board(&["", "", "", "1111.....", ".....11111"]);
    let ((ax, ay), (bx, by)) = (center(3 * WIDTH + 3), center(4 * WIDTH + 5));
    assert!(((ax - bx).hypot(ay - by) - 2.0 * ROW_HEIGHT).abs() < 1e-12);
    let ways = |size: f64| {
        (-1600..=1600)
            .filter(|&k| b.trace(k as f64 / 20.0, 0, size).cell.is_some_and(|c| c < 2 * WIDTH))
            .count()
    };
    let [easy, medium, hard] = [0, 1, 2].map(|level| ways(Game::new(level, 1).size()));
    println!("through a gap: {easy}, {medium}, and {hard} of 3201 aims");
    assert!(easy > medium && medium > hard && hard > 0);
    assert_eq!(ways(0.88), 0);
}

#[test]
fn three_pop_and_what_hung_from_them_falls() {
    let mut b = board(&["1122......", ".13.......", "...4......"]);
    // A pair only sticks.
    let mut pair = board(&["1.2......."]);
    assert_eq!(pair.place(1, 2), (vec![], vec![]));
    assert_eq!(pair.0[1], 2);
    // 3 still hangs from the 2s. 4 hangs from 3.
    let (mut popped, dropped) = b.place(10, 1);
    popped.sort();
    assert_eq!((popped, dropped), (vec![0, 1, 10, 11], vec![]));
    let (mut popped, mut dropped) = b.place(4, 2);
    popped.sort();
    dropped.sort();
    assert_eq!((popped, dropped), (vec![2, 3, 4], vec![12, 23]));
    assert!(b.is_empty());
}

#[test]
fn there_is_no_room_past_the_last_row() {
    // One tall column in the way of a straight shot.
    let mut b = board(&[]);
    for r in 0..ROWS {
        b.0[r * WIDTH + 4] = 1 + (r % 2) as u8;
    }
    assert_eq!(b.trace(0.0, 0, 0.7).cell, None);
    assert!(b.trace(-70.0, 0, 0.7).cell.is_some());
}

/// Playing the hints clears every board, and what each shot does is what the
/// aim said. Undoing it all and playing again deals the same bubbles.
fn clear_boards(level: u8) {
    let mut shots = Vec::new();
    for seed in 0..100 {
        let mut g = Game::new(level, seed);
        let mut played = Vec::new();
        while !g.solved() {
            assert!(played.len() < 250, "level {level}, seed {seed}: never cleared");
            assert!(!g.stuck());
            let h = g.hint().expect("a board with bubbles has a hint");
            if h.swap {
                g.swap();
            }
            assert!(g.hand().iter().all(|&k| k != 0 && g.board().has(k)));
            let (trace, clears) = g.aim(h.degrees);
            assert_eq!(clears, h.clears);
            let hand = g.hand();
            let out = g.shoot(h.degrees).expect("hints fit");
            assert_eq!((Some(out.cell), out.color), (trace.cell, hand[0]));
            assert!(level > 0 || (g.misses(), g.lowered()) == ((0, 0), 0));
            assert_eq!((out.path, out.popped.len() + out.dropped.len()), (trace.path, clears));
            assert!(g.board().loose().is_empty());
            played.push((h, g.hand()));
        }
        assert_eq!((g.hand(), g.hint()), ([0, 0], None));
        shots.push(played.len());

        if seed < 10 {
            let end = *g.board();
            while g.undo() {}
            let first = *g.board();
            assert_eq!(first, *Game::new(level, seed).board());
            assert_eq!((g.misses().0, g.lowered()), (0, 0));
            while g.redo() {}
            assert_eq!(*g.board(), end);
            while g.undo() {}
            // Undo kept the first shot's swap, if it had one.
            for (i, (h, hand)) in played.into_iter().enumerate() {
                if i > 0 && h.swap {
                    g.swap();
                }
                g.shoot(h.degrees);
                assert_eq!(g.hand(), hand);
            }
            assert!(g.solved());
        }
    }
    shots.sort();
    println!("level {level}: {} shots, 90% within {}", shots[50], shots[90]);
}

#[test]
fn every_easy_board_can_be_cleared() {
    clear_boards(0);
}
#[test]
fn every_medium_board_can_be_cleared() {
    clear_boards(1);
}
#[test]
fn every_hard_board_can_be_cleared() {
    clear_boards(2);
}

/// On Easy, someone who shoots anywhere a third of the time still rarely runs
/// out of room. On the others the ceiling catches up with them more, and they
/// can always undo.
#[test]
fn careless_play_runs_out_of_room_only_on_harder_levels() {
    let mut rng = Rng::new(7);
    let mut ran_out = [0; 3];
    for seed in 0..150 {
        let mut g = Game::new((seed % 3) as u8, seed);
        for _ in 0..250 {
            if g.solved() {
                break;
            }
            if g.stuck() {
                ran_out[g.level() as usize] += 1;
                assert!(g.hint().is_none() || g.lowered() == 0);
                assert!(g.undo() && !g.stuck());
                break;
            }
            let h = g.hint().unwrap();
            if rng.below(3) == 0 {
                g.shoot(rng.below(160) as f64 - 80.0);
            } else {
                if h.swap {
                    g.swap();
                }
                g.shoot(h.degrees);
            }
        }
    }
    println!("ran out of room in {ran_out:?} of 50 each");
    assert!(ran_out[0] <= 2 && ran_out[1] < 25 && ran_out[2] > ran_out[1]);
}

#[test]
fn a_shot_with_no_room_changes_nothing() {
    let mut g = Game::new(2, 3);
    let mut refused = false;
    for _ in 0..200 {
        let before = g.save();
        if g.shoot(0.0).is_none() {
            assert_eq!(g.save(), before);
            refused = true;
            break;
        }
    }
    assert!(refused, "shooting straight up fills the middle");
}

#[test]
fn swap_restart_undo_and_redo() {
    let mut g = Game::new(1, 11);
    let [a, b] = g.hand();
    assert_eq!(g.swap(), a != b);
    assert_eq!(g.hand(), [b, a]);
    assert!(!g.can_undo() && !g.undo() && !g.restart());
    let dealt = *g.board();
    g.shoot(12.0);
    g.shoot(-30.0);
    let later = g.clone();
    assert!(g.undo() && g.can_redo() && g.redo());
    assert_eq!(g.save(), later.save());
    assert!(g.restart() && *g.board() == dealt && g.undo());
    assert_eq!(g.board(), later.board());
    // A new shot leaves nothing to redo.
    g.undo();
    g.shoot(5.0);
    assert!(!g.can_redo());
}

#[test]
fn saves_come_back_whole_and_damage_is_refused() {
    let mut g = Game::new(2, 99);
    for d in [-50.0, 0.0, 33.0, 61.5] {
        g.shoot(d);
    }
    g.undo();
    let data = g.save();
    let mut back = Game::load(&data).expect("loads");
    assert_eq!(back.save(), data);
    back.shoot(20.0);
    g.shoot(20.0);
    assert_eq!(back.save(), g.save());

    assert!((0..data.len()).all(|n| Game::load(&data[..n]).is_none()));
    for at in 0..data.len() {
        for value in [0, 1, 7, 255] {
            let mut bad = data.clone();
            bad[at] = value;
            // Whatever loads has to be playable.
            if let Some(mut g) = Game::load(&bad) {
                g.hint();
                g.shoot(10.0);
            }
        }
    }
}

#[test]
fn rows_are_packed() {
    assert_eq!((row_len(0), row_len(1)), (WIDTH, WIDTH - 1));
    assert!((ROW_HEIGHT - 0.75f64.sqrt()).abs() < 1e-12);
}

/// Only shots that pop nothing count. Enough of them lower the ceiling, which
/// takes the bubbles with it and leaves room for a row fewer.
#[test]
fn misses_lower_the_ceiling() {
    for level in [1, 2] {
        let mut g = Game::new(level, 21);
        let (mut misses, patience) = g.misses();
        let mut lowered = 0;
        for shot in 0..2000 {
            if g.stuck() {
                break;
            }
            let before = (*g.board(), g.lowered());
            // Every quarter of a degree, out of order.
            let d = (shot * 149 % 641) as f64 * 0.25 - 80.0;
            let (trace, _) = g.aim(d);
            let Some(out) = g.shoot(d) else { continue };
            assert_eq!(out.path, trace.path);
            // It stopped where the bubbles are drawn, not where they began.
            let ((x, y), (cx, cy)) = (*out.path.last().unwrap(), center(out.cell));
            assert!((x - cx).hypot(y - cy - before.1 as f64 * ROW_HEIGHT) < 0.75);
            assert!(out.cell / WIDTH + before.1 < ROWS);

            misses += out.popped.is_empty() as u8;
            assert_eq!(out.lowered, misses == patience);
            if out.lowered {
                (misses, lowered) = (0, lowered + 1);
                assert!(g.undo() && (*g.board(), g.lowered()) == before);
                assert_eq!(g.misses().0, patience - 1);
                assert!(g.redo());
            }
            assert_eq!((g.misses().0, g.lowered()), (misses, lowered));
        }
        // Aiming anywhere ends with a bubble past the last row, or no way in.
        assert!(g.stuck() && lowered > 0, "level {level}");
        let end = g.save();
        assert_eq!(Game::load(&end).expect("loads").save(), end);
        assert!(g.restart() && (g.misses().0, g.lowered()) == (0, 0));
        assert!(g.undo() && g.save() != end && g.stuck());
    }
}

#[test]
fn a_lower_ceiling_leaves_less_room() {
    let b = board(&["1212121212"]);
    let deep = b.trace(0.0, 11, 0.7);
    assert!(deep.cell.is_some_and(|c| c / WIDTH == 1));
    assert_eq!(b.trace(0.0, 12, 0.7).cell, None);
    assert_eq!(b.depth(), 1);
}
