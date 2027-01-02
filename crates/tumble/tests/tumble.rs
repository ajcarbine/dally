use dally_rng::Rng;
use dally_tumble::board::{HIGH, POINTS, PRISM, WIDE};
use dally_tumble::deal::{is_covered, LAYOUTS};
use dally_tumble::{Board, Game, Level, Power, Setup, Spot, Step, Swap, LEVELS};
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
            made.push((turning(line), if goes_up(line) { Power::Row } else { Power::Column }));
        }
    }
    made
}

#[derive(Debug, PartialEq)]
struct Happened {
    gone: BTreeSet<At>,
    turned: Vec<(At, Power)>,
    fired: Vec<(At, Power)>,
    made: Vec<(At, Power)>,
    new: Vec<(At, u8)>,
    uncovered: Vec<(At, u8)>,
    points: u32,
}

fn happened(step: &Step) -> Happened {
    Happened {
        gone: step.gone.iter().map(|&s| at(s)).collect(),
        turned: step.turned.iter().map(|&(s, p)| (at(s), p)).collect(),
        fired: step.fired.iter().map(|&(s, p)| (at(s), p)).collect(),
        made: step.made.iter().map(|&(s, p)| (at(s), p)).collect(),
        new: step.new.iter().map(|&(s, c)| (at(s), c)).collect(),
        uncovered: step.uncovered.iter().map(|&(s, n)| (at(s), n)).collect(),
        points: step.points,
    }
}

/// How many layers are over each square.
fn layers(board: &Board) -> Vec<Vec<u8>> {
    (0..WIDE).map(|x| (0..HIGH).map(|y| board.layers(spot((x, y)))).collect()).collect()
}

/// Each step of a swap, and what's left. `covers` has how many layers are over each square.
fn swapped(board: &Plain, covers: &mut [Vec<u8>], setup: &Setup, a: At, b: At) -> Option<(Vec<Happened>, Plain)> {
    let mut now = board.clone();
    let (one, two) = (*now.get(a.0)?.get(a.1)?, *now.get(b.0)?.get(b.1)?);
    let prism = one.0 == PRISM || two.0 == PRISM;
    let both = one.1.is_some() && two.1.is_some();
    if one.0 == two.0 && !both {
        return None;
    }
    (now[a.0][a.1], now[b.0][b.1]) = (two, one);
    let mut supply = (0..).map(|n| setup.next(n));
    let mut steps: Vec<Happened> = Vec::new();
    loop {
        let first = steps.is_empty();
        let lines = lines(&now);
        let pair = [a, b];
        let made = makes(&lines, if first { &pair } else { &[] });
        let mut gone: BTreeSet<At> = lines.iter().flatten().copied().collect();
        let everything: Vec<At> = (0..WIDE).flat_map(|x| (0..now[x].len()).map(move |y| (x, y))).collect();
        let mut fired = Vec::new();
        let mut turned: Vec<(At, Power)> = Vec::new();
        let mut done = BTreeSet::new();
        // Power-ups that go off, for the points.
        let mut count = 0;
        // Two power-ups are swapped, so now `two` is at `a`.
        if first && both && !prism {
            count = 2;
            let (p, q) = (two.1.unwrap(), one.1.unwrap());
            let mut near = 0;
            match (p, q) {
                (Power::Burst, Power::Burst) => {
                    fired = vec![(a, p), (b, q)];
                    near = 2;
                }
                (Power::Burst, line) | (line, Power::Burst) => {
                    let (x, y) = if p == Power::Burst { a } else { b };
                    for k in 0..3 {
                        fired.push(match line {
                            Power::Row => ((x, y.clamp(1, setup.rows - 2) + k - 1), line),
                            _ => ((x.clamp(1, setup.columns - 2) + k - 1, y), line),
                        });
                    }
                }
                _ => fired = vec![(a, p), (b, if p == Power::Row { Power::Column } else { Power::Row })],
            }
            for &(from, power) in &fired {
                gone.extend(everything.iter().filter(|&&(x, y)| match power {
                    Power::Row => y == from.1,
                    Power::Column => x == from.0,
                    _ => x.abs_diff(from.0) <= near && y.abs_diff(from.1) <= near,
                }));
            }
            gone.extend([a, b]);
            done.extend([a, b]);
        }
        if first && prism {
            let both_prisms = one.0 == PRISM && two.0 == PRISM;
            gone.extend([a, b]);
            gone.extend(everything.iter().filter(|&&(x, y)| both_prisms || now[x][y].0 == one.0.min(two.0)));
            for at in [a.min(b), a.max(b)] {
                if now[at.0][at.1].0 == PRISM {
                    count += 1;
                    fired.push((at, Power::Prism));
                    done.insert(at);
                }
            }
            // The whole color matches the power-up it was swapped with.
            if let (false, Some(power)) = (both_prisms, if one.0 == PRISM { two.1 } else { one.1 }) {
                for &(x, y) in &everything {
                    if now[x][y].0 == one.0.min(two.0) && now[x][y].1.is_none() {
                        now[x][y].1 = Some(power);
                        turned.push(((x, y), power));
                    }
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
            count += turned.iter().all(|t| t.0 != at) as usize;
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
        let points = POINTS * gone.len() as u32 * (steps.len() + 1 + count) as u32;
        let mut uncovered = Vec::new();
        for &(x, y) in gone.iter().filter(|&&(x, y)| covers[x][y] > 0) {
            uncovered.push(((x, y), covers[x][y] - 1));
        }
        uncovered.iter().for_each(|&((x, y), n)| covers[x][y] = n);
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
                let color = supply.next().unwrap();
                new.push(((x, column.len()), color));
                column.push((color, None));
            }
        }
        steps.push(Happened { gone, turned, fired, made, new, uncovered, points });
    }
}

#[test]
fn swaps_follow_the_rules() {
    let mut rng = Rng::new(1);
    let (mut chains, mut fired, mut made) = (0, [0; 5], [0; 5]);
    // Each pair of power-ups that were swapped with each other.
    let mut pairs = [[0; 5]; 5];
    let mut uncovered = 0;
    let mut boards = 0;
    while boards < 1000 {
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
        for _ in 0..rng.below(WIDE * HIGH) {
            board.cover(spot((rng.below(WIDE), rng.below(HIGH))), rng.below(3) as u8);
        }
        // With fewer, chain reactions might never end.
        let setup = Setup { columns: WIDE, rows: HIGH, colors: colors.max(4), seed: boards };
        let before = plain(&board);
        let offered: Vec<Swap> = board.swaps().collect();
        for x in 0..WIDE {
            for y in 0..HIGH {
                for to in [(x + 1, y), (x, y + 1)] {
                    let swap = Swap::between(spot((x, y)), spot(to)).unwrap();
                    let mut covers = layers(&board);
                    let expected = swapped(&before, &mut covers, &setup, (x, y), to);
                    assert_eq!(offered.contains(&swap), expected.is_some());
                    let steps: Vec<Happened> = board.chain(swap, &setup).iter().map(happened).collect();
                    let Some((wanted, left)) = expected else {
                        assert!(steps.is_empty() && board.after(swap, &setup).is_none());
                        continue;
                    };
                    let after = board.after(swap, &setup).unwrap();
                    assert_eq!(steps, wanted);
                    assert_eq!(plain(&after), left);
                    assert_eq!(layers(&after), covers);
                    assert_eq!(after.covered(), covers.iter().flatten().map(|&n| n as u32).sum::<u32>());
                    uncovered += steps.iter().map(|s| s.uncovered.len()).sum::<usize>();
                    assert_eq!(after.points(), steps.iter().map(|s| s.points).sum::<u32>());
                    assert_eq!(after.tiles(), WIDE * HIGH);
                    if let (Some(p), Some(q)) = (before[x][y].1, before[to.0][to.1].1) {
                        let (p, q) = (p as usize, q as usize);
                        pairs[p.min(q)][p.max(q)] += 1;
                    }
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
    assert!(uncovered > 500, "{uncovered}");
    assert!(fired[1..].iter().all(|&n| n > 100), "{fired:?}");
    assert!(made[1..].iter().all(|&n| n > 10), "{made:?}");
    assert!((1..5).all(|p| (p..5).all(|q| pairs[p][q] > 10)), "{pairs:?}");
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

/// Boards seldom run out of swaps, and no level drags on.
#[test]
fn hints_uncover_every_square() {
    for (level, most) in LEVELS.into_iter().zip([15, 30, 45]) {
        let (w, h) = level.size();
        let mut lost = 0;
        let mut lengths = Vec::new();
        for seed in 0..100 {
            let mut game = Game::new(level, seed);
            assert!((0..WIDE).all(|x| game.board().height(x) == if x < w { h } else { 0 }));
            assert!(!game.board().has_line() && !game.is_endless() && game.board().covered() > 0);
            let mut swaps = 0;
            while let Some(swap) = game.hint() {
                let covered = game.board().covered();
                assert!(covered > 0 && game.swap(swap.at, swap.other()));
                assert!(game.board().covered() <= covered && game.board().tiles() == w * h, "it's always full");
                swaps += 1;
            }
            lengths.push(swaps);
            assert!(game.won() != game.lost());
            lost += game.lost() as usize;
            // It's over, so nothing else moves.
            let done = game.save();
            for swap in game.board().swaps().collect::<Vec<_>>() {
                assert!(!game.swap(swap.at, swap.other()));
            }
            assert_eq!(game.save(), done);
        }
        assert!(lost <= 2, "{level:?}: {lost} of 100 lost");
        lengths.sort();
        assert!(lengths[50] <= most, "{level:?}: {} swaps", lengths[50]);
    }
}

/// None is too small to aim for, or covers so much that anywhere will do. Left and right match.
#[test]
fn layouts_cover_part_of_the_board() {
    for level in LEVELS {
        let size = level.size();
        for layout in 0..LAYOUTS {
            let covered: BTreeSet<At> = squares(|x, y| x < size.0 && y < size.1 && is_covered(layout, size, (x, y)));
            let share = 100 * covered.len() / (size.0 * size.1);
            assert!((25..=65).contains(&share), "{level:?}, layout {layout}: {share}%");
            assert!(covered.iter().all(|&(x, y)| covered.contains(&(size.0 - 1 - x, y))), "{level:?}, layout {layout}");
        }
        let seen: BTreeSet<u32> = (0..60).map(|seed| Game::new(level, seed).board().covered()).collect();
        assert!(seen.len() > 3);
        let board = *Game::new(level, 1).board();
        assert!(layers(&board).iter().flatten().all(|&n| n == 0 || n == level.layers()));
        assert_eq!(Game::endless(level, 1).board().covered(), 0);
    }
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
fn saves_bring_everything_back() {
    let mut rng = Rng::new(6);
    for (seed, level) in LEVELS.into_iter().enumerate() {
        let mut game = Game::new(level, seed as u64);
        wander(&mut game, &mut rng);
        (0..3).for_each(|_| assert!(game.undo()));
        let data = game.save();
        let mut back = Game::load(&data).expect("it was just saved");
        assert_eq!(back.save(), data);
        assert_eq!((back.level(), back.is_endless(), back.board()), (game.level(), game.is_endless(), game.board()));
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
                for _ in 0..50 {
                    let Some(swap) = game.hint() else { break };
                    assert!(game.swap(swap.at, swap.other()));
                }
            }
        }
    }
}

/// Endless games saved when the goal was in points still open. Others had a goal that's gone.
#[test]
fn old_endless_games_still_open() {
    let old = |level: u8, goal: u32, done: [u8; 5], ahead: u8| {
        let mut data = vec![3, level];
        data.extend(goal.to_le_bytes());
        data.extend(5u64.to_le_bytes());
        data.extend([5, 0, 0, 0]);
        data.extend(done);
        data.extend([1, 0, 0, 0, ahead]);
        data
    };
    let saves = [([189, 165, 13, 131, 28], 45, 1220), ([174, 46, 174, 11, 37], 24, 1870), ([46, 164, 167, 78, 173], 165, 180)];
    for (level, (done, ahead, points)) in saves.into_iter().enumerate() {
        let mut game = Game::load(&old(level as u8, 0, done, ahead)).expect("it's endless");
        assert!(game.is_endless());
        assert_eq!(game.board().points(), points);
        assert!(game.redo());
        assert!(Game::load(&old(level as u8, 20_000, done, ahead)).is_none());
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
        assert!(game.is_endless());
        assert!(!game.board().has_line());
        let start = game.save();
        // Only Hard ones end, and not soon. Hints make them last even longer.
        let hard = level == Level::Hard;
        for _ in 0..if hard { 3000 } else { 600 } {
            assert!(!game.won() && game.board().tiles() == w * h);
            if game.lost() {
                break;
            }
            let hint = game.hint().expect("there's a swap");
            let swaps: Vec<Swap> = game.board().swaps().collect();
            assert!(swaps.contains(&hint));
            let swap = if !hard && rng.below(2) == 0 { hint } else { swaps[rng.below(swaps.len())] };
            let points = game.board().points();
            assert!(game.swap(swap.at, swap.other()) && game.board().points() > points);
        }
        if game.lost() {
            ended += 1;
            assert_eq!(game.hint(), None);
            assert!(game.undo() && !game.lost() && game.redo());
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

/// A board of 8 by 10 with nothing lined up, and power-ups where they're wanted.
fn board_with(powers: &[(At, Power)]) -> (Board, Setup) {
    let columns: Vec<Vec<u8>> = (0..WIDE).map(|x| (0..HIGH).map(|y| 1 + ((x + 2 * y) % 5) as u8).collect()).collect();
    let mut board = Board::new(columns).unwrap();
    assert!(!board.has_line());
    powers.iter().for_each(|&(at, power)| board.set_power(spot(at), power));
    (board, Setup { columns: WIDE, rows: HIGH, colors: 5, seed: 1 })
}

/// What the first step of a swap clears.
fn clears(powers: [(At, Power); 2]) -> BTreeSet<At> {
    let (board, setup) = board_with(&powers);
    let swap = Swap::between(spot(powers[0].0), spot(powers[1].0)).unwrap();
    board.chain(swap, &setup)[0].gone.iter().map(|&s| at(s)).collect()
}

fn squares(wanted: impl Fn(usize, usize) -> bool) -> BTreeSet<At> {
    (0..WIDE).flat_map(|x| (0..HIGH).map(move |y| (x, y))).filter(|&(x, y)| wanted(x, y)).collect()
}

#[test]
fn power_ups_combine() {
    use Power::*;
    // Three lines around the burst, or the three by the edge.
    assert_eq!(clears([((3, 4), Row), ((4, 4), Burst)]), squares(|_, y| (3..=5).contains(&y)));
    assert_eq!(clears([((3, 0), Row), ((4, 0), Burst)]), squares(|_, y| y <= 2));
    assert_eq!(clears([((3, 9), Burst), ((4, 9), Row)]), squares(|_, y| y >= 7));
    assert_eq!(clears([((7, 4), Burst), ((7, 5), Column)]), squares(|x, _| x >= 5));
    // The burst is on the left once they've traded.
    assert_eq!(clears([((3, 4), Column), ((4, 4), Burst)]), squares(|x, _| (2..=4).contains(&x)));
    // A row and a column, even from two of a kind.
    for (p, q) in [(Row, Column), (Row, Row), (Column, Column), (Column, Row)] {
        for to in [(4, 4), (3, 5)] {
            let gone = clears([((3, 4), p), (to, q)]);
            assert_eq!(gone.len(), WIDE + HIGH - 1, "{p:?} {q:?}");
        }
    }
    assert_eq!(clears([((3, 4), Burst), ((4, 4), Burst)]), squares(|x, y| (1..=6).contains(&x) && (2..=6).contains(&y)));
    assert_eq!(clears([((3, 4), Prism), ((4, 4), Prism)]).len(), WIDE * HIGH);
}

#[test]
fn a_prism_turns_a_whole_color_into_the_power_up_beside_it() {
    for power in [Power::Row, Power::Column, Power::Burst] {
        let (board, setup) = board_with(&[((3, 4), Power::Prism), ((4, 4), power)]);
        let color = board.color(spot((4, 4)));
        let step = board.chain(Swap::between(spot((3, 4)), spot((4, 4))).unwrap(), &setup).remove(0);
        let same = squares(|x, y| board.color(spot((x, y))) == color).len();
        assert_eq!(step.turned.len(), same - 1);
        assert!(step.turned.iter().all(|t| t.1 == power));
        assert_eq!(step.fired.iter().filter(|f| f.1 == power).count(), same);
        // It's worth the two of them, not one for each tile that turned.
        assert_eq!(step.points, POINTS * 3 * step.gone.len() as u32);
    }
}

#[test]
fn four_in_a_line_clear_across_it() {
    for (across, power) in [(true, Power::Column), (false, Power::Row)] {
        // Four with one out of line, which the swap puts in.
        let (board, setup) = board_with(&[]);
        let mut columns: Vec<Vec<u8>> = plain(&board).iter().map(|c| c.iter().map(|t| t.0).collect()).collect();
        for k in 0..4 {
            let (x, y) = if across { (2 + k, 4) } else { (4, 2 + k) };
            let (x, y) = if k != 1 { (x, y) } else if across { (x, y + 1) } else { (x + 1, y) };
            columns[x][y] = 6;
        }
        let board = Board::new(columns).unwrap();
        let (from, to) = if across { ((3, 5), (3, 4)) } else { ((5, 3), (4, 3)) };
        let step = board.chain(Swap::between(spot(from), spot(to)).unwrap(), &setup).remove(0);
        assert_eq!(step.made, [(spot(to), power)]);
    }
}
