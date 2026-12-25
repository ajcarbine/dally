use dally_minesweeper::generator::generate;
use dally_minesweeper::rng::Rng;
use dally_minesweeper::solver::{solve, Oracle, UNKNOWN};
use dally_minesweeper::{cell, Game, Grid, Status};

/// Solver oracle that knows the true layout but never perturbs.
struct Truth<'a> {
    grid: &'a Grid,
    mines: &'a [bool],
}
impl Oracle for Truth<'_> {
    fn open(&mut self, tile: usize) -> i8 {
        assert!(!self.mines[tile], "solver opened a mine at {tile}");
        self.grid.neighbors(tile).iter().filter(|&&n| self.mines[n]).count() as i8
    }
}

fn assert_no_guess(w: usize, h: usize, n: usize, seeds: std::ops::Range<u64>) {
    let grid = Grid::square(w, h);
    for seed in seeds {
        let mut rng = Rng::new(seed);
        let start = rng.below(grid.len());
        let mines = generate(&grid, n, start, true, &mut rng);
        assert_eq!(mines.iter().filter(|&&m| m).count(), n);
        assert!(!mines[start]);
        assert!(grid.neighbors(start).iter().all(|&t| !mines[t]));

        let mut board = vec![UNKNOWN; grid.len()];
        let mut truth = Truth { grid: &grid, mines: &mines };
        board[start] = truth.open(start);
        let ret = solve(&grid, Some(n as i32), &mut board, &mut truth);
        assert_eq!(ret, 0, "{w}x{h}/{n} seed {seed} not solvable without guessing");
    }
}

#[test]
fn beginner_boards_need_no_guessing() {
    assert_no_guess(9, 9, 10, 0..200);
}

#[test]
fn intermediate_boards_need_no_guessing() {
    assert_no_guess(16, 16, 40, 0..60);
}

#[test]
fn expert_boards_need_no_guessing() {
    assert_no_guess(30, 16, 99, 0..20);
}

#[test]
fn dense_boards_still_generate() {
    assert_no_guess(9, 9, 35, 0..5);
}

#[test]
fn hints_can_solve_a_whole_game() {
    for seed in 0..20 {
        let mut g = Game::new(16, 16, 40, seed, true);
        g.reveal(8 * 16 + 8);
        let mut steps = 0;
        while g.status() == Status::Playing {
            let t = g.hint().expect("a no-guess board always has a safe move");
            let opened = g.reveal(t);
            assert!(!opened.is_empty());
            assert_ne!(g.status(), Status::Lost);
            steps += 1;
            assert!(steps < 256);
        }
        assert_eq!(g.status(), Status::Won);
        assert_eq!(g.flag_count(), 40);
    }
}

#[test]
fn first_click_opens_an_area_and_undo_survives_death() {
    let mut g = Game::new(9, 9, 10, 7, true);
    let opened = g.reveal(40);
    assert!(opened.len() >= 9, "first click should cascade");
    assert_eq!(g.board()[40], 0);

    // Find a mine by elimination of what's open, then click it.
    let save = g.save();
    let loaded = Game::load(&save).unwrap();
    assert_eq!(loaded.board(), g.board());
    let mine = (0..81)
        .find(|&t| {
            let mut probe = loaded.clone();
            probe.reveal(t);
            probe.status() == Status::Lost
        })
        .unwrap();
    g.reveal(mine);
    assert_eq!(g.status(), Status::Lost);
    assert_eq!(g.board()[mine], cell::EXPLODED);
    assert!(g.undo());
    assert_eq!(g.status(), Status::Playing);
    assert_eq!(g.board()[mine], cell::HIDDEN);
}

#[test]
fn leaving_before_the_first_click_keeps_the_board() {
    for seed in [1, 2, u64::MAX] {
        let mut g = Game::new(9, 9, 10, seed, true);
        let mut back = Game::load(&g.save()).unwrap();
        g.reveal(40);
        back.reveal(40);
        assert_eq!(back.save(), g.save());
    }
}

#[test]
fn saves_without_a_seed_load_once_the_mines_are_placed() {
    let mut g = Game::new(9, 9, 10, 1, true);
    let old = |g: &Game| g.save()[..g.save().len() - 8].to_vec();
    assert!(Game::load(&old(&g)).is_none());
    g.reveal(40);
    assert_eq!(Game::load(&old(&g)).unwrap().board(), g.board());
}

#[test]
fn chording_opens_neighbors() {
    let mut g = Game::new(9, 9, 10, 3, true);
    g.reveal(40);
    // Read the layout out of a save (byte 10 onwards is the mine bitmap).
    let save = g.save();
    let is_mine = |t: usize| save[10 + t / 8] & (1 << (t % 8)) != 0;
    let grid = Grid::square(9, 9);
    let b = g.board().to_vec();
    let target = (0..81)
        .find(|&t| {
            (1..=8).contains(&b[t]) && grid.neighbors(t).iter().any(|&n| b[n] == cell::HIDDEN && !is_mine(n))
        })
        .expect("some number borders a hidden safe square");
    // Wrong flags count: chord does nothing.
    assert!(g.chord(target).is_empty());
    for &n in grid.neighbors(target) {
        if is_mine(n) {
            g.toggle_flag(n);
        }
    }
    let opened = g.chord(target);
    assert!(!opened.is_empty());
    assert_ne!(g.status(), Status::Lost);
}

/// On phones, the web version reshapes Hard to suit the screen.
#[test]
fn reshaped_expert_boards_need_no_guessing() {
    assert_no_guess(12, 40, 99, 0..10);
    assert_no_guess(19, 25, 98, 0..10);
    assert_no_guess(40, 12, 99, 0..10);
}

#[test]
fn hitting_a_mine_shows_the_rest_only_when_asked() {
    for seed in 0..50 {
        let mut g = Game::new(9, 9, 10, seed, true);
        g.reveal(40);
        let hidden: Vec<usize> = (0..81).filter(|&t| g.board()[t] == cell::HIDDEN).collect();
        let is_mine = |t: usize| {
            let mut probe = g.clone();
            probe.reveal(t);
            probe.status() == Status::Lost
        };
        let (mines, safe): (Vec<usize>, Vec<usize>) = hidden.into_iter().partition(|&t| is_mine(t));
        assert_eq!(mines.len(), 10);
        let Some(&wrong) = safe.first() else { continue };
        g.toggle_flag(mines[0]);
        g.toggle_flag(wrong);
        assert!(!g.show_mines(), "not before a mine is hit");

        let before = g.board().to_vec();
        g.reveal(mines[1]);
        // Only the mine that was hit changes, so neither the others nor the wrong flag show.
        let mut hit = before.clone();
        hit[mines[1]] = cell::EXPLODED;
        assert_eq!(g.board(), hit);

        assert!(g.show_mines());
        let mut shown = hit;
        for &m in &mines[2..] {
            shown[m] = cell::MINE;
        }
        shown[wrong] = cell::WRONG_FLAG;
        assert_eq!(g.board(), shown);

        // One undo goes back to before the hit, and play goes on.
        assert!(g.undo());
        assert_eq!(g.board(), before);
        assert_eq!(g.status(), Status::Playing);
        assert!(!g.reveal(*safe.last().unwrap()).is_empty() || safe.len() == 1);
    }
}
