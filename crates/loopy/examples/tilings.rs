//! Every board type at every size and level, to judge by eye, and how long each takes to make.
//!
//!     cargo run --release -p dally-loopy --example tilings -- 1 > boards.html
//!
//! The number is the seed. A page goes to standard output, and the times to standard error.

use dally_loopy::{generate, Shape, KINDS, LEVELS, LINE};
use dally_rng::Rng;
use std::time::Instant;

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let jobs: Vec<(usize, usize)> = (0..KINDS.len()).flat_map(|k| (0..3).map(move |s| (k, s))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let mut out: Vec<(usize, String, String)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            while let Some(&(k, size)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let (html, log) = board(k, size, seed);
                mine.push((k * 3 + size, html, log));
            }
            mine
        };
        let threads: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("a board failed")).collect()
    });
    out.sort_by_key(|o| o.0);
    println!("<body style='display:flex;flex-wrap:wrap;gap:16px;font:14px sans-serif'>");
    for (_, html, log) in out {
        println!("{html}");
        eprintln!("{log}");
    }
}

fn board(k: usize, size: usize, seed: u64) -> (String, String) {
    let kind = KINDS[k];
    let (mut html, mut log) = (String::new(), format!("{:<24}", format!("{kind:?} {size}")));
    for level in LEVELS {
        let start = Instant::now();
        let puzzle = generate(Shape::sized(kind, size, true, seed as u16), level, &mut Rng::new(seed)).expect("a real shape");
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let grid = &puzzle.grid;
        let at = |d: usize| grid.dots[d].at;
        let range = |f: fn(&dally_loopy::grid::Dot) -> f64| grid.dots.iter().map(f).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let ((x0, x1), (y0, y1)) = (range(|d| d.at.x), range(|d| d.at.y));
        if level as usize == 0 {
            let least = grid.edges.iter().map(|e| at(e.dots[0]).far(at(e.dots[1]))).fold(f64::MAX, f64::min);
            log += &format!("{:>4} faces {:>4} edges {:>3.0}px |", grid.faces.len(), grid.edges.len(), least / (x1 - x0) * 350.0);
        }
        let given = puzzle.clues.iter().flatten().count();
        let wrong = if puzzle.level == level { "" } else { "!" };
        log += &format!(" {ms:>6.0}ms {:>3}%{wrong:1}", given * 100 / grid.faces.len());
        let mut lines: String = String::new();
        for (e, edge) in grid.edges.iter().enumerate() {
            let [a, b] = edge.dots.map(at);
            let look = if puzzle.solution[e] == LINE { "#000' stroke-width='.16" } else { "#bbb' stroke-width='.04" };
            lines += &format!("<path d='M{:.2} {:.2}L{:.2} {:.2}' stroke='{look}'/>", a.x, a.y, b.x, b.y);
        }
        for (face, clue) in grid.faces.iter().zip(&puzzle.clues) {
            if let Some(clue) = clue {
                lines += &format!("<text x='{:.2}' y='{:.2}'>{clue}</text>", face.middle.x, face.middle.y + 0.18);
            }
        }
        let view = format!("{:.2} {:.2} {:.2} {:.2}", x0 - 0.2, y0 - 0.2, x1 - x0 + 0.4, y1 - y0 + 0.4);
        html += &format!("<div>{kind:?} {level:?}<br><svg width=230 height=300 viewBox='{view}' font-size='.5' text-anchor='middle' stroke-linecap='round'>{lines}</svg></div>");
    }
    (html, log)
}
