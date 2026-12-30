use dally_rng::Rng;
use dally_tumble::board::{HIGH, POINTS, PRISM, WIDE};
use dally_tumble::{solve, Board, Endless, Game, Level, Power, Setup, Spot, Step, Swap, LEVELS};
use std::collections::BTreeSet;

type At = (usize, usize);
/// The color and power of each tile in each column, from the bottom.
type Plain = Vec<Vec<(u8, Option<Power>)>>;

fn spot((x, y): At) -> Spot {
    Spot { x: x as u8, y: y as u8 }
}
fn at(spot: Spot) -> At {
    (spot.x as usize, spot.y as usize)
}

fn plain(board: &Board) -> Plain {
    (0..WIDE).map(|x| (0..board.height(x)).map(|y| (board.color(spot((x, y))), board.power(spot((x, y))))).collect()).collect()
}

/// The rules, written the slow and obvious way. Every whole line, as the squares in it.
fn lines(board: &Plain) -> Vec<Vec<At>> {
    let color = |x: usize, y: usize| board.get(x).and_then(|c| c.get(y)).map(|t| t.0).filter(|&c| c != PRISM);
    let mut out = Vec::new();
    for x in 0..WIDE {
        for y in 0..HIGH {
            let Some(own) = color(x, y) else { continue };
            for (dx, dy) in [(0, 1), (1, 0)] {
                let starts = x < dx || y < dy || color(x - dx, y - dy) != Some(own);
                let line: Vec<At> = (0..).map(|k| (x + k * dx, y + k * dy)).take_while(|&(x, y)| color(x, y) == Some(own)).collect();
                if starts && line.len() >= 3 {
                    out.push(line);
                }
            }
        }
    }
    out
}

fn makes(lines: &[Vec<At>], swapped: &[At]) -> Vec<(At, Power)> {
    let goes_up = |line: &Vec<At>| line[0].0 == line[1].0;
    let turning = |line: &Vec<At>| *line.iter().find(|at| swapped.contains(at)).unwrap_or(&line[line.len() / 2]);
    let mut left: Vec<&Vec<At>> = Vec::new();
    let mut made = Vec::new();
    for line in lines {
        if line.len() >= 5 { made.push((turning(line), Power::Prism)) } else { left.push(line) }
    }
    while let Some((i, j, meet)) = left.iter().enumerate().filter(|(_, l)| goes_up(l)).find_map(|(i, a)| {
        left.iter().enumerate().filter(|(_, l)| !goes_up(l)).find_map(|(j, b)| Some((i, j, *a.iter().find(|at| b.contains(at))?)))
    }) {
        made.push((meet, Power::Burst));
        left = left.iter().enumerate().filter(|&(k, _)| k != i && k != j).map(|(_, &l)| l).collect();
    }
    for line in left {
        if line.len() == 4 && made.iter().all(|m| m.0 != turning(line)) {
            made.push((turning(line), if goes_up(line) { Power::Column } else { Power::Row }));
        }
    }
    made
}

#[derive(Debug, PartialEq)]
struct Happened {
    gone: BTreeSet<At>,
    fired: Vec<(At, Power)>,
    made: Vec<(At, Power)>,
    new: Vec<(At, u8)>,
    points: u32,
}

fn happened(step: &Step) -> Happened {
    Happened {
        gone: step.gone.iter().map(|&s| at(s)).collect(),
        fired: step.fired.iter().map(|&(s, p)| (at(s), p)).collect(),
        made: step.made.iter().map(|&(s, p)| (at(s), p)).collect(),
        new: step.new.iter().map(|&(s, c)| (at(s), c)).collect(),
        points: step.points,
    }
}

/// Each step of a swap, and what's left.
fn swapped(board: &Plain, setup: &Setup, a: At, b: At) -> Option<(Vec<Happened>, Plain)> {
    let mut now = board.clone();
    let (one, two) = (*now.get(a.0)?.get(a.1)?, *now.get(b.0)?.get(b.1)?);
    let prism = one.0 == PRISM || two.0 == PRISM;
    if one.0 == two.0 && !prism {
        return None;
    }
    (now[a.0][a.1], now[b.0][b.1]) = (two, one);
    let mut supply = (0..).map_while(|n| setup.next(n));
    let mut steps: Vec<Happened> = Vec::new();
    loop {
        let first = steps.is_empty();
        let lines = lines(&now);
        let pair = [a, b];
        let made = makes(&lines, if first { &pair } else { &[] });
        let mut gone: BTreeSet<At> = lines.iter().flatten().copied().collect();
        let everything: Vec<At> = (0..WIDE).flat_map(|x| (0..now[x].len()).map(move |y| (x, y))).collect();
        let mut fired = Vec::new();
        let mut done = BTreeSet::new();
        if first && prism {
            let both = one.0 == PRISM && two.0 == PRISM;
            gone.extend([a, b]);
            gone.extend(everything.iter().filter(|&&(x, y)| both || now[x][y].0 == one.0.min(two.0)));
            for at in [a.min(b), a.max(b)] {
                if now[at.0][at.1].0 == PRISM {
                    fired.push((at, Power::Prism));
                    done.insert(at);
                }
            }
        }
        if gone.is_empty() {
            return (!first).then_some((steps, now));
        }
        while let Some(&at) = gone.iter().find(|at| now[at.0][at.1].1.is_some() && !done.contains(at)) {
            done.insert(at);
            let power = now[at.0][at.1].1.unwrap();
            fired.push((at, power));
            let left = |c: u8| everything.iter().filter(|&&(x, y)| now[x][y].0 == c && !gone.contains(&(x, y))).count();
            let most = (1..=6).fold(1, |best, c| if left(c) > left(best) { c } else { best });
            let hit = everything.iter().filter(|&&(x, y)| match power {
                Power::Row => y == at.1,
                Power::Column => x == at.0,
                Power::Burst => x.abs_diff(at.0) <= 1 && y.abs_diff(at.1) <= 1,
                Power::Prism => now[x][y].0 == most,
            });
            let hit: Vec<At> = hit.filter(|at| made.iter().all(|m| m.0 != **at)).copied().collect();
            gone.extend(hit);
        }
        let points = POINTS * gone.len() as u32 * (steps.len() as u32 + 1);
        for &((x, y), power) in &made {
            gone.remove(&(x, y));
            now[x][y] = (if power == Power::Prism { PRISM } else { now[x][y].0 }, Some(power));
        }
        for (x, column) in now.iter_mut().enumerate() {
            *column = column.iter().enumerate().filter(|&(y, _)| !gone.contains(&(x, y))).map(|(_, &t)| t).collect();
        }
        let mut new = Vec::new();
        for (x, column) in now.iter_mut().enumerate().take(setup.columns) {
            while column.len() < setup.rows {
                let Some(color) = supply.next() else { break };
                new.push(((x, column.len()), color));
                column.push((color, None));
            }
        }
        steps.push(Happened { gone, fired, made, new, points });
    }
}

#[test]
fn swaps_follow_the_rules() {
    let mut rng = Rng::new(1);
    let (mut chains, mut fired, mut made) = (0, [0; 5], [0; 5]);
    let mut boards = 0;
    while boards < 700 {
        let colors = 2 + rng.below(5);
        let columns: Vec<Vec<u8>> = (0..WIDE).map(|_| (0..rng.below(HIGH + 1)).map(|_| 1 + rng.below(colors) as u8).collect()).collect();
        let mut board = Board::new(columns).unwrap();
        // Few boards of two colors have no lines, so break up any there are.
        for _ in 0..40 {
            let Some(line) = lines(&plain(&board)).pop() else { break };
            let mut columns: Vec<Vec<u8>> = plain(&board).iter().map(|c| c.iter().map(|t| t.0).collect()).collect();
            columns[line[1].0][line[1].1] = 1 + rng.below(6) as u8;
            board = Board::new(columns).unwrap();
        }
        assert_eq!(board.has_line(), !lines(&plain(&board)).is_empty());
        if board.has_line() {
            continue;
        }
        boards += 1;
        for _ in 0..rng.below(7) {
            let x = rng.below(WIDE);
            if board.height(x) > 0 {
                let power = [Power::Row, Power::Column, Power::Burst, Power::Prism][rng.below(4)];
                board.set_power(spot((x, rng.below(board.height(x)))), power);
            }
        }
        let supply = (0..rng.below(30)).map(|_| 1 + rng.below(colors) as u8).collect();
        // Every fourth one has no end to its tiles.
        let endless = (boards % 4 == 0 && colors > 4).then_some(Endless { seed: boards, colors });
        let setup = Setup { columns: WIDE, rows: HIGH, supply, endless };
        let before = plain(&board);
        let offered: Vec<Swap> = board.swaps().collect();
        for x in 0..WIDE {
            for y in 0..HIGH {
                for to in [(x + 1, y), (x, y + 1)] {
                    let swap = Swap::between(spot((x, y)), spot(to)).unwrap();
                    let expected = swapped(&before, &setup, (x, y), to);
                    assert_eq!(offered.contains(&swap), expected.is_some());
                    let steps: Vec<Happened> = board.chain(swap, &setup).iter().map(happened).collect();
                    let Some((wanted, left)) = expected else {
                        assert!(steps.is_empty() && board.after(swap, &setup).is_none());
                        continue;
                    };
                    let after = board.after(swap, &setup).unwrap();
                    assert_eq!(steps, wanted);
                    assert_eq!(plain(&after), left);
                    assert_eq!(after.points(), steps.iter().map(|s| s.points).sum::<u32>());
                    let dropped = steps.iter().map(|s| s.new.len()).sum::<usize>();
                    assert_eq!(after.waiting(&setup), setup.supply.len().saturating_sub(dropped));
                    assert!(endless.is_none() || after.tiles() == WIDE * HIGH);
                    chains += (steps.len() > 1) as usize;
                    for step in &steps {
                        step.fired.iter().for_each(|f| fired[f.1 as usize] += 1);
                        step.made.iter().for_each(|m| made[m.1 as usize] += 1);
                    }
                }
            }
        }
    }
    assert!(chains > 500, "{chains}");
    assert!(fired[1..].iter().all(|&n| n > 100), "{fired:?}");
    assert!(made[1..].iter().all(|&n| n > 10), "{made:?}");
}

#[test]
fn only_neighbors_trade() {
    let middle = spot((2, 2));
    for x in 0..5usize {
        for y in 0..5usize {
            let near = x.abs_diff(2) + y.abs_diff(2) == 1;
            assert_eq!(Swap::between(middle, spot((x, y))).is_some(), near, "{x}, {y}");
            assert_eq!(Swap::between(middle, spot((x, y))), Swap::between(spot((x, y)), middle));
        }
    }
}

fn boards(level: Level, seeds: std::ops::Range<u64>) {
    let (w, h) = level.size();
    for seed in seeds {
        let mut game = Game::new(level, seed);
        assert!((0..WIDE).all(|x| game.board().height(x) == if x < w { h } else { 0 }));
        assert!(!game.board().has_line() && game.goal() > 0 && game.goal().is_multiple_of(50));
        assert_eq!(game.waiting(), level.tiles() - w * h);
        while !game.won() {
            let swap = game.hint().expect("the goal can be reached");
            assert!(game.swap(swap.at, swap.other()));
            assert!(game.waiting() == 0 || game.board().tiles() == w * h, "it stays full until they run out");
        }
        assert_eq!(game.hint(), None);
        // It's over, so nothing else moves.
        let done = game.save();
        for swap in game.board().swaps().collect::<Vec<_>>() {
            assert!(!game.swap(swap.at, swap.other()));
        }
        assert_eq!(game.save(), done);
    }
}

#[test]
fn hints_win_easy_boards() {
    boards(Level::Easy, 0..100);
}
#[test]
fn hints_win_medium_boards() {
    boards(Level::Medium, 0..100);
}
#[test]
fn hints_win_hard_boards() {
    boards(Level::Hard, 0..50);
}
// In two parts, so they can run at the same time.
#[test]
fn hints_win_more_hard_boards() {
    boards(Level::Hard, 50..100);
}

/// Swap at random until it's over.
fn wander(game: &mut Game, rng: &mut Rng) {
    while !game.won() && !game.lost() {
        let swaps: Vec<Swap> = game.board().swaps().collect();
        let swap = swaps[rng.below(swaps.len())];
        assert!(game.swap(swap.other(), swap.at));
    }
}

#[test]
fn the_solver_keeps_its_word() {
    let mut rng = Rng::new(3);
    for seed in 0..20 {
        let mut game = Game::new(Level::Hard, seed);
        for _ in 0..5 {
            let swaps: Vec<Swap> = game.board().swaps().collect();
            let swap = swaps[rng.below(swaps.len())];
            game.swap(swap.at, swap.other());
        }
        if let Some(plan) = solve(game.board(), game.setup(), game.goal(), 2_000) {
            let end = plan.iter().fold(*game.board(), |b, &swap| b.after(swap, game.setup()).expect("it's allowed"));
            assert!(end.points() >= game.goal());
        }
        assert_eq!(solve(game.board(), game.setup(), u32::MAX, 500), None);
    }
}

#[test]
fn a_swap_that_does_nothing_changes_nothing() {
    let mut game = Game::new(Level::Medium, 3);
    let before = game.save();
    let (w, h) = Level::Medium.size();
    let offered: Vec<Swap> = game.board().swaps().collect();
    for x in 0..=w {
        for y in 0..=h {
            for to in [(x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                if Swap::between(spot((x, y)), spot(to)).is_none_or(|s| !offered.contains(&s)) {
                    assert!(!game.swap(spot((x, y)), spot(to)));
                    assert!(game.chain(spot((x, y)), spot(to)).is_empty());
                }
            }
        }
    }
    assert_eq!(game.save(), before);
}

#[test]
fn undo_and_redo_go_all_the_way() {
    let mut rng = Rng::new(4);
    for seed in 0..20 {
        let mut game = Game::new(LEVELS[seed as usize % 3], seed);
        let mut seen = vec![*game.board()];
        while !game.won() && !game.lost() {
            let swaps: Vec<Swap> = game.board().swaps().collect();
            let swap = swaps[rng.below(swaps.len())];
            game.swap(swap.at, swap.other());
            seen.push(*game.board());
        }
        for board in seen.iter().rev().skip(1) {
            assert!(game.undo());
            assert_eq!(game.board(), board);
        }
        assert!(!game.undo());
        for board in &seen[1..] {
            assert!(game.redo());
            assert_eq!(game.board(), board);
        }
        assert!(!game.redo());
        assert!(game.restart());
        assert_eq!(game.board(), &seen[0]);
        assert!(!game.restart());
        assert!(game.redo());
    }
}

#[test]
fn going_back_leads_to_a_win() {
    let mut rng = Rng::new(5);
    let mut went = 0;
    for seed in 0..45 {
        let mut game = Game::new(LEVELS[seed as usize % 3], seed);
        wander(&mut game, &mut rng);
        if game.won() {
            continue;
        }
        assert_eq!(game.hint(), None);
        assert!(game.rewind());
        went += 1;
        while !game.won() {
            let swap = game.hint().expect("it can be reached from here");
            assert!(game.swap(swap.at, swap.other()));
        }
    }
    assert!(went > 20, "{went}");
}

#[test]
fn saves_bring_everything_back() {
    let mut rng = Rng::new(6);
    for (seed, level) in LEVELS.into_iter().enumerate() {
        let mut game = Game::new(level, seed as u64);
        wander(&mut game, &mut rng);
        (0..3).for_each(|_| assert!(game.undo()));
        game.hint();
        let data = game.save();
        let mut back = Game::load(&data).expect("it was just saved");
        assert_eq!(back.save(), data);
        assert_eq!((back.level(), back.goal(), back.board()), (game.level(), game.goal(), game.board()));
        assert_eq!(back.hint(), game.hint());
        while game.redo() {
            assert!(back.redo());
        }
        assert!(!back.redo());
        while game.undo() {
            assert!(back.undo());
        }
        assert_eq!(back.board(), game.board());
        assert!(!back.undo());
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut game = Game::new(Level::Easy, 7);
    let swap = game.hint().unwrap();
    game.swap(swap.at, swap.other());
    let data = game.save();
    assert!((0..data.len()).all(|n| Game::load(&data[..n]).is_none()));
    assert!(Game::load(&[&data[..], &[0]].concat()).is_none());
    // Changing any byte either fails or gives a game that still works.
    let mut rng = Rng::new(8);
    for i in 0..data.len() {
        for _ in 0..4 {
            let mut bad = data.clone();
            bad[i] = rng.below(256) as u8;
            if let Some(mut game) = Game::load(&bad) {
                assert_eq!(game.save(), bad);
                game.rewind();
                while !game.won() {
                    let swap = game.hint().expect("it was checked");
                    assert!(game.swap(swap.at, swap.other()));
                }
            }
        }
    }
}

/// It ends when no swap is left, and only then. The board is full all along.
#[test]
fn endless_games_go_on_until_no_swap_is_left() {
    let mut rng = Rng::new(9);
    let mut ended = 0;
    for seed in 0..24 {
        let level = LEVELS[seed as usize % 3];
        let (w, h) = level.size();
        let mut game = Game::endless(level, seed);
        assert_eq!((game.goal(), game.waiting(), game.is_endless()), (0, 0, true));
        assert!(!game.board().has_line());
        let start = game.save();
        for _ in 0..600 {
            assert!(!game.won() && game.board().tiles() == w * h);
            if game.lost() {
                break;
            }
            let hint = game.hint().expect("there's a swap");
            let swaps: Vec<Swap> = game.board().swaps().collect();
            assert!(swaps.contains(&hint));
            let swap = if rng.below(2) == 0 { hint } else { swaps[rng.below(swaps.len())] };
            let points = game.board().points();
            assert!(game.swap(swap.at, swap.other()) && game.board().points() > points);
        }
        if game.lost() {
            ended += 1;
            assert_eq!(game.hint(), None);
            assert!(!game.rewind() && game.undo() && !game.lost() && game.redo());
        }
        // The same tiles come each time, however it's reached.
        (0..5).for_each(|_| assert!(game.undo()));
        let data = game.save();
        let mut back = Game::load(&data).expect("it was just saved");
        assert_eq!((back.save(), back.board()), (data.clone(), game.board()));
        while game.redo() {
            assert!(back.redo());
        }
        assert_eq!(back.board(), game.board());
        assert!((0..data.len()).step_by(7).all(|n| Game::load(&data[..n]).is_none()));
        while game.undo() {}
        assert_eq!(game.board(), Game::load(&start).unwrap().board());
    }
    assert!(ended > 0, "none ended");
}
