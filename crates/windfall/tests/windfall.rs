use dally_windfall::board::{center, exists, neighbors, row_len, CELLS, ROW_HEIGHT};
use dally_windfall::{Board, Game, Power, HIDDEN, LIMIT, ROWS, WIDTH};
use dally_rng::Rng;

fn angles() -> impl Iterator<Item = f64> {
    (-160..=160).map(|k| k as f64 / 160.0 * LIMIT)
}

fn board(rows: &[&str]) -> Board {
    let mut b = Board { cells: [0; CELLS], down: 0 };
    for (r, row) in rows.iter().enumerate() {
        for (c, k) in row.bytes().enumerate() {
            b.cells[r * WIDTH + c] = if k == b'.' { 0 } else { k - b'0' };
        }
    }
    b
}

/// What a shot clears, in order of cell.
fn land(b: &mut Board, cell: usize, hit: Option<usize>, bubble: u8) -> (Vec<usize>, Vec<usize>) {
    let mut cleared = b.land(cell, hit, bubble);
    cleared.popped.sort();
    cleared.dropped.sort();
    (cleared.popped, cleared.dropped)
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
    let up = b.trace(0.0, 0.7);
    assert_eq!(up.path.len(), 2);
    assert!(up.path[1].1 == 0.5 && up.cell.is_some_and(|c| c < WIDTH));
    for d in angles() {
        let t = b.trace(d, 0.7);
        assert!(t.path.iter().all(|p| (0.349..=9.651).contains(&p.0)), "{d}: left the board");
        assert!(t.path.windows(2).all(|w| w[1].1 < w[0].1), "{d}: went back down");
        // It bounces at the angle it came in, so the slope never changes.
        let slope = |w: &[(f64, f64)]| ((w[1].0 - w[0].0) / (w[1].1 - w[0].1)).abs();
        assert!(t.path.windows(2).all(|w| (slope(w) - d.to_radians().tan().abs()).abs() < 1e-6));
    }
    assert_eq!(b.trace(f64::NAN, 0.7), up);
    assert_eq!(b.trace(500.0, 0.7), b.trace(LIMIT, 0.7));
}

#[test]
fn shots_land_beside_what_they_touch() {
    for seed in 0..30 {
        let g = Game::new((seed % 3) as u8, seed);
        for d in angles() {
            let t = g.aim(d).0;
            let cell = t.cell.expect("a new board has room");
            let first = g.board().hidden();
            assert!(exists(cell) && g.board().cells[cell] == 0 && cell / WIDTH >= first);
            assert!(cell / WIDTH == first || neighbors(cell).any(|c| g.board().cells[c] != 0));
            let ((x, y), (cx, cy)) = (*t.path.last().unwrap(), center(cell));
            assert!((x - cx).hypot(y - cy - g.board().down as f64 * ROW_HEIGHT) < 0.75, "seed {seed}, {d}: jumped");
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
            .filter(|&k| b.trace(k as f64 / 20.0, size).cell.is_some_and(|c| c < 2 * WIDTH))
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
    assert!(pair.land(1, None, 2).is_empty());
    assert_eq!(pair.cells[1], 2);
    // 3 still hangs from the 2s. 4 hangs from 3.
    assert_eq!(land(&mut b, 10, None, 1), (vec![0, 1, 10, 11], vec![]));
    assert_eq!(land(&mut b, 4, None, 2), (vec![2, 3, 4], vec![12, 23]));
    assert!(b.is_empty());
}

#[test]
fn there_is_no_room_past_the_last_row() {
    // One tall column in the way of a straight shot.
    let mut b = board(&[]);
    for r in 0..ROWS {
        b.cells[r * WIDTH + 4] = 1 + (r % 2) as u8;
    }
    assert_eq!(b.trace(0.0, 0.7).cell, None);
    assert!(b.trace(-70.0, 0.7).cell.is_some());
}

/// Playing the hints clears every board, and what each shot does is what the
/// aim said. Undoing it all and playing again deals the same bubbles.
fn clear_boards(level: u8) {
    let mut shots = Vec::new();
    for seed in 0..100 {
        let mut g = Game::new(level, seed);
        let mut played = Vec::new();
        let (hidden, held) = (g.board().hidden(), g.held().len());
        let (mut freed, mut used) = (0, 0);
        assert!(hidden > 0 && hidden <= HIDDEN && held > 0 && g.points() == 0);
        while !g.solved() {
            assert!(played.len() < 250, "level {level}, seed {seed}: never cleared");
            assert!(!g.stuck());
            let h = g.hint().expect("a board with bubbles has a hint");
            g.follow(&h);
            assert!(g.hand().iter().all(|&k| k != 0 && g.board().has(k)));
            let (before, held) = (g.points(), g.held());
            let (trace, clears) = g.aim(h.degrees);
            assert_eq!(clears, h.clears);
            let (hand, stash) = (g.hand(), g.stash());
            let out = g.shoot(h.degrees).expect("hints fit");
            assert_eq!((Some(out.cell), out.color), (trace.cell, if h.power != 0 { h.power } else { hand[0] }));
            // A power-up goes before the hand, which stays as it was.
            assert!(h.power == 0 || g.hand()[0] == hand[0] || !g.board().has(hand[0]));
            assert!(g.solved() || g.stash().len() + (h.power != 0) as usize == stash.len() + out.freed.len());
            assert_eq!(g.loaded(), 0);
            assert!(level > 0 || g.pace() == (0, 0) && g.board().down <= 0);
            assert_eq!((out.path, out.cleared.len()), (trace.path, clears));
            assert_eq!(g.points(), before + out.points);
            assert_eq!(out.points > 0, clears > 0);
            // A power-up is freed when its bubble goes, and only then.
            assert_eq!(g.held().len() + out.freed.len(), held.len());
            assert!(out.freed.iter().all(|f| held.contains(f)));
            assert!(g.held().iter().all(|&(cell, _)| g.board().cells[cell] != 0));
            freed += out.freed.len();
            used += Power::from_bubble(out.color).is_some() as usize;
            assert!(g.board().loose().is_empty());
            played.push((h, g.hand()));
        }
        assert_eq!((g.hand(), g.hint()), ([0, 0], None));
        assert_eq!((g.board().hidden(), g.held().len(), freed), (0, 0, held));
        assert!(g.stash().is_empty() && used <= held && g.points() > 0);
        shots.push(played.len());

        if seed < 10 {
            let end = (*g.board(), g.points());
            while g.undo() {}
            let first = *g.board();
            assert_eq!(first, *Game::new(level, seed).board());
            assert_eq!((g.pace().0, g.board().hidden(), g.held().len(), g.points()), (0, hidden, held, 0));
            while g.redo() {}
            assert_eq!((*g.board(), g.points()), end);
            while g.undo() {}
            // Undo kept what the first hint got ready.
            for (i, (h, hand)) in played.into_iter().enumerate() {
                if i > 0 {
                    g.follow(&h);
                }
                g.shoot(h.degrees);
                assert_eq!(g.hand(), hand);
            }
            assert!(g.solved() && g.points() == end.1);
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
                assert!(g.hint().is_none() || g.board().down <= 0);
                assert!(g.undo() && !g.stuck());
                break;
            }
            let h = g.hint().unwrap();
            if rng.below(3) == 0 {
                g.shoot(rng.below(160) as f64 - 80.0);
            } else {
                g.follow(&h);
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

/// Boards saved before there was room for more rows open as they were left, and
/// go on under the new rules.
#[test]
fn older_saves_still_open() {
    let saves: [&[u8]; 3] = [include_bytes!("saves/v3-easy.bin"), include_bytes!("saves/v3-medium.bin"), include_bytes!("saves/v3-hard.bin")];
    for (level, (data, (down, points))) in saves.into_iter().zip([(-3, 30), (-4, 90), (-4, 150)]).enumerate() {
        let mut g = Game::load(data).expect("loads");
        assert_eq!((g.level() as usize, g.board().down, g.points(), g.pace().0), (level, down, points, 0));
        // After the version, level, and seed, there's the first board, and then this one.
        let (cells, state) = (19 * WIDTH, (data.len() - 18) / 11);
        let now = &data[10 + state..][..cells];
        assert_eq!(&g.board().cells[..cells], now);
        assert!(g.board().cells[cells..].iter().all(|&k| k == 0));
        assert_eq!(Game::load(&g.save()).expect("loads").save(), g.save());

        assert!(g.redo() && g.redo() && !g.redo());
        assert_eq!(std::iter::from_fn(|| g.undo().then_some(())).count(), 9);
        while !g.solved() && !g.stuck() {
            let h = g.hint().unwrap();
            g.follow(&h);
            g.shoot(h.degrees).unwrap();
        }
        assert!(g.solved());
        assert!((0..data.len()).step_by(7).all(|n| Game::load(&data[..n]).is_none()));
    }
}

/// On Medium and Hard, at least as many rows start out of sight as in view.
#[test]
fn hard_is_deeper_faster_and_clumpier_than_medium() {
    let clumped = |level| {
        let (mut joined, mut all) = (0, 0);
        for seed in 0..100 {
            let g = Game::new(level, seed);
            let b = g.board();
            for c in (b.hidden() * WIDTH..CELLS).filter(|&c| b.cells[c] != 0) {
                joined += (b.group(c).len() >= 3) as usize;
                all += 1;
            }
        }
        joined * 100 / all
    };
    let [_, medium, hard] = [0, 1, 2].map(|level| {
        let g = Game::new(level, 1);
        assert!(level == 0 || g.board().hidden() >= g.board().depth());
        (g.board().hidden(), g.pace().1, clumped(level))
    });
    assert!(hard.0 > medium.0 && hard.1 < medium.1 && hard.2 > medium.2);
}

#[test]
fn rows_are_packed() {
    assert_eq!((row_len(0), row_len(1)), (WIDTH, WIDTH - 1));
    assert!((ROW_HEIGHT - 0.75f64.sqrt()).abs() < 1e-12);
}

/// Every shot counts, whatever it pops. Enough of them bring everything down a
/// row: first the rows out of sight, and then the ceiling, which leaves room
/// for a row fewer.
#[test]
fn shots_bring_everything_down() {
    for level in [1, 2] {
        let mut g = Game::new(level, 21);
        let (mut since, pace) = g.pace();
        let mut popped = 0;
        for shot in 0..2000 {
            if g.stuck() {
                break;
            }
            let before = *g.board();
            // Every quarter of a degree, out of order.
            let d = (shot * 149 % 641) as f64 * 0.25 - 80.0;
            let (trace, _) = g.aim(d);
            let Some(out) = g.shoot(d) else { continue };
            assert_eq!(out.path, trace.path);
            // It stopped where the bubbles are drawn, not where they began.
            let ((x, y), (cx, cy)) = (*out.path.last().unwrap(), center(out.cell));
            assert!((x - cx).hypot(y - cy - before.down as f64 * ROW_HEIGHT) < 0.75);
            assert!((out.cell / WIDTH) as i32 + (before.down as i32) < ROWS as i32);

            since += 1;
            popped += !out.cleared.is_empty() as usize;
            if since == pace {
                since = 0;
                assert!(out.rows > 0);
                assert!(g.undo() && *g.board() == before);
                assert_eq!(g.pace().0, pace - 1);
                assert!(g.redo());
            }
            assert_eq!((g.pace().0, g.board().down), (since, before.down + out.rows as i8));
        }
        assert!(popped > 0);
        // Aiming anywhere ends with a bubble past the last row, or no way in.
        assert!(g.stuck() && g.board().down > Game::new(level, 21).board().down, "level {level}");
        let end = g.save();
        assert_eq!(Game::load(&end).expect("loads").save(), end);
        assert!(g.restart() && g.pace().0 == 0 && g.points() == 0);
        assert!(g.undo() && g.save() != end && g.stuck());
    }
}

/// Rows out of sight are full, so what comes into view always has something to
/// hang from. Bubbles there can't be reached, matched, or cleared.
#[test]
fn hidden_rows_wait_their_turn() {
    let mut b = board(&["1111111111", "111111111", "11.2222222"]);
    b.down = -2;
    assert_eq!((b.hidden(), b.lowered(), b.depth()), (2, 0, 1));
    assert!(!b.has(3) && b.has(1));
    let up = b.trace(0.0, 0.7);
    assert!(up.cell.is_some_and(|c| c / WIDTH == 3) && up.hit.is_some_and(|c| c / WIDTH == 2));
    let mut colors = b;
    assert_eq!(land(&mut colors, 22, None, 1), (vec![20, 21, 22], vec![]));
    let mut bomb = b;
    assert_eq!(land(&mut bomb, 22, None, Power::Bomb.bubble()), (vec![20, 21, 23, 24], vec![]));
    for left in [colors, bomb] {
        assert!((0..2 * WIDTH).all(|c| left.cells[c] == b.cells[c]));
    }

    for seed in 0..60 {
        let mut g = Game::new((seed % 3) as u8, seed);
        while !g.solved() && !g.stuck() {
            let h = g.hint().unwrap();
            g.follow(&h);
            let before = *g.board();
            let out = g.shoot(h.degrees).unwrap();
            assert!(out.cleared.popped.iter().chain(&out.cleared.dropped).all(|c| c / WIDTH >= before.hidden()));
            let hidden = g.board().hidden() * WIDTH;
            assert!((0..hidden).all(|c| !exists(c) || g.board().cells[c] == before.cells[c] && before.cells[c] != 0));
            // There's always something in view to shoot at.
            assert!(g.solved() || g.board().depth() >= 4 || hidden == 0);
        }
    }
}

#[test]
fn each_power_up_clears_what_it_says() {
    let b = board(&["1123311223", "112331122", "4455566644", "4........"]);
    let clear = |cell, hit, power: Power| land(&mut b.clone(), cell, hit, power.bubble());

    // Everything within two, and then what's left hanging.
    let (popped, dropped) = clear(31, Some(21), Power::Bomb);
    assert_eq!(popped, [10, 11, 12, 20, 21, 22, 23, 30]);
    assert!(dropped.is_empty());
    // Both groups it touches, though one is a pair.
    assert_eq!(clear(32, Some(22), Power::Any), (vec![22, 23, 24], vec![]));
    assert_eq!(clear(31, Some(21), Power::Any), (vec![20, 21, 22, 23, 24, 30], vec![]));
    // The row it hits, and what hung from it.
    assert_eq!(clear(32, Some(22), Power::Row), ((20..30).collect(), vec![30]));
    // The color it hits, wherever it is.
    assert_eq!(clear(31, Some(21), Power::Color), (vec![20, 21, 28, 29, 30], vec![]));
    assert_eq!(clear(32, Some(22), Power::Color), (vec![22, 23, 24], vec![]));

    // None of them stick, even when they clear nothing.
    let mut bare = board(&["1........."]);
    for power in Power::ALL {
        let mut after = bare;
        after.land(9, None, power.bubble());
        assert_eq!(after.cells[9], 0);
    }
    assert!(bare.land(9, None, Power::Color.bubble()).is_empty());
    assert_eq!(land(&mut bare, 9, None, Power::Row.bubble()), (vec![0], vec![]));
}

/// A freed power-up is kept until it's loaded, and undoing the shot puts it back
/// in its bubble.
#[test]
fn freed_power_ups_are_kept_until_loaded() {
    let mut seen = 0;
    for seed in 0..40 {
        let mut g = Game::new((seed % 3) as u8, seed);
        assert!(!g.load_power(Power::Bomb.bubble()) && g.loaded() == 0);
        while !g.solved() && !g.stuck() {
            let h = g.hint().unwrap();
            g.follow(&h);
            let (before, held, stash) = (g.save(), g.held(), g.stash());
            let out = g.shoot(h.degrees).unwrap();
            let after = g.save();
            if let (Some(&(_, power)), false) = (out.freed.first(), g.solved()) {
                // Loading leaves the hand alone, and swapping puts it back.
                let hand = g.hand();
                assert!(g.stash().contains(&power) && !hand.contains(&power));
                assert!(g.load_power(power) && (g.loaded(), g.hand()) == (power, hand));
                assert_eq!(Game::load(&g.save()).expect("loads").loaded(), power);
                assert!(g.swap() && (g.loaded(), g.hand()) == (0, hand));
                assert_eq!(g.save(), after);
                seen += 1;
            }
            assert!(g.undo() && (g.held(), g.stash()) == (held, stash));
            assert_eq!(Game::load(&before).unwrap().board(), g.board());
            assert!(g.redo() && g.save() == after);
        }
    }
    assert!(seen > 50);
}

/// More for a bigger group, and more still for bubbles that fall.
#[test]
fn bigger_shots_are_worth_more_each() {
    let mut popped = [0; 20];
    let mut fell = [0; 40];
    for seed in 0..60 {
        let mut g = Game::new((seed % 3) as u8, seed);
        while !g.solved() && !g.stuck() {
            let h = g.hint().unwrap();
            g.follow(&h);
            let out = g.shoot(h.degrees).unwrap();
            let (p, d) = (out.cleared.popped.len(), out.cleared.dropped.len());
            if d == 0 && p < popped.len() {
                popped[p] = out.points;
            } else if p == 3 && d < fell.len() {
                fell[d] = out.points - 30;
            }
        }
    }
    assert_eq!((popped[3], popped[4]), (30, 80));
    let each = |v: &[u32]| {
        let some: Vec<f64> = v.iter().enumerate().filter(|p| *p.1 > 0).map(|(n, &p)| p as f64 / n as f64).collect();
        assert!(some.len() > 3 && some.is_sorted());
    };
    popped[..3].fill(0); // power-ups with little to clear
    each(&popped);
    each(&fell);
    assert!((3..10).all(|n| popped[n] == 0 || fell[n] == 0 || fell[n] > popped[n]));
}

#[test]
fn a_lower_ceiling_leaves_less_room() {
    let b = board(&["1212121212"]);
    let deep = Board { down: 11, ..b }.trace(0.0, 0.7);
    assert!(deep.cell.is_some_and(|c| c / WIDTH == 1));
    assert_eq!(Board { down: 12, ..b }.trace(0.0, 0.7).cell, None);
    assert_eq!(b.depth(), 1);
}

/// Rows go in at the top without moving anything in view, and there are always more to come.
#[test]
fn endless_games_never_run_out_of_rows() {
    let mut rng = Rng::new(12);
    let (mut ended, mut freed, mut grew) = (0, 0, 0);
    for seed in 0..18 {
        let level = (seed % 3) as u8;
        let mut g = Game::endless(level, seed);
        assert!(g.is_endless() && g.added() == 0);
        let first = g.save();
        let mut seen = Vec::new();
        while !g.stuck() && seen.len() < 150 {
            let h = g.hint().expect("a board with bubbles has a hint");
            g.follow(&h);
            let before = (*g.board(), g.added());
            let lean = rng.below(11) as f64 - 5.0;
            let Some(out) = g.shoot(h.degrees + lean).or_else(|| g.shoot(h.degrees)) else { break };
            freed += out.freed.len();
            let new = (g.added() - before.1) as usize;
            assert!(new.is_multiple_of(2) && g.board().hidden() >= 2 && !g.solved());
            assert_eq!(g.board().down as i32 + new as i32, before.0.down as i32 + out.rows as i32);
            // What was there and wasn't cleared is still there, in the same color.
            let gone = |c: &usize| out.cleared.popped.contains(c) || out.cleared.dropped.contains(c);
            for c in (0..CELLS).filter(|&c| c + new * WIDTH < CELLS) {
                let now = g.board().cells[c + new * WIDTH];
                if gone(&c) {
                    assert_eq!(now, 0);
                } else if c != out.cell {
                    assert_eq!(now, before.0.cells[c]);
                }
            }
            assert!((0..g.board().hidden() * WIDTH).all(|c| exists(c) == (g.board().cells[c] != 0)));
            assert!(g.board().loose().is_empty());
            assert!(g.held().iter().all(|&(cell, _)| g.board().cells[cell] != 0));
            assert!(g.held().len() + g.stash().len() <= 5);
            assert!(g.hand().iter().all(|&k| k != 0 && g.board().has(k)));
            seen.push((*g.board(), g.points(), g.hand()));
        }
        // Some end before their first rows run out.
        grew += (g.added() > 0) as usize;
        ended += g.stuck() as usize;

        let data = g.save();
        let mut back = Game::load(&data).expect("loads");
        assert_eq!(back.save(), data);
        for (board, points, _) in seen.iter().rev() {
            assert_eq!((back.board(), back.points()), (board, *points));
            assert!(back.undo());
        }
        assert!(!back.undo() && back.board() == Game::load(&first).unwrap().board());
        assert!((0..data.len()).step_by(97).all(|n| Game::load(&data[..n]).is_none()));
    }
    println!("{ended} of 18 ended, and {freed} power-ups were freed");
    assert!(ended > 0 && freed > 20 && grew > 9, "{grew}");
}

/// Each shot is a whole board to save, so an endless game keeps only the latest.
#[test]
fn endless_games_take_back_the_last_500_shots() {
    let mut g = Game::endless(0, 1);
    for _ in 0..520 {
        let h = g.hint().unwrap();
        g.follow(&h);
        g.shoot(h.degrees).unwrap();
    }
    assert_eq!(std::iter::from_fn(|| g.undo().then_some(())).count(), 500);
}

#[test]
fn damaged_endless_saves_are_refused_or_playable() {
    let mut g = Game::endless(2, 5);
    for d in [-50.0, 0.0, 33.0, 61.5, 10.0, -20.0, 45.0] {
        g.shoot(d);
    }
    let data = g.save();
    for at in 0..data.len() {
        for value in [0, 1, 7, 255] {
            let mut bad = data.clone();
            bad[at] = value;
            if let Some(mut g) = Game::load(&bad) {
                g.hint();
                (0..12).for_each(|k| drop(g.shoot(k as f64 * 5.0 - 30.0)));
            }
        }
    }
}
