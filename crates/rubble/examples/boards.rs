//! Writes a page of generated boards, to judge them by eye:
//!
//!     cargo run -p dally-rubble --example boards -- [how many] [first seed] [style] > boards.html

use dally_rng::Rng;
use dally_rubble::generate::{board, board_of, STYLES};
use dally_rubble::{Brick, Game, Kind, CELLS, ROW, WIDTH};

const THEMES: [&str; 5] = ["dalliance", "amethyst", "ember", "ocean", "sage"];

macro_rules! css {
    ($path:literal) => {
        include_str!(concat!("../../../web/src/", $path))
    };
}

fn face(brick: Brick, paint: u8, gem: &str, x: usize, y: usize) -> String {
    let (kind, icon) = match brick.kind {
        Kind::Plain => ("", ""),
        Kind::Burst => (" burst", r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 0l2.700 7.200 7-3.200-3.200 7L24 12l-5.500 2.900 3.200 6.800-7-3.200L12 24l-2.700-5.500-7 3.200 3.200-6.800L0 12l5.500-1L2.300 4l7 3.200z"/></svg>"#),
        Kind::Solid => (" solid", ""),
        Kind::Mover => (" mover", ""),
    };
    let gem = if brick.holds.is_some() { gem } else { "" };
    let hits = if brick.hits > 1 { brick.hits.to_string() } else { String::new() };
    format!(
        r#"<div class="rb-brick k{}{kind} p{paint}" style="left:{}cqw;top:{}cqw">{icon}{gem}{hits}</div>"#,
        brick.hits, x * 10, (y as f64 * ROW + 0.2) * 10.0
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut number = |or: u64| args.next().map_or(or, |a| a.parse().expect("a number"));
    let (many, first) = (number(100), number(1));
    let only = args.next().map(|name| STYLES.iter().position(|s| s.name.eq_ignore_ascii_case(&name)).expect("a style"));
    let corners: Vec<(f64, f64)> = (0..6).map(|i| (i as f64 * 60.0).to_radians().sin_cos()).map(|(s, c)| (c, s)).collect();
    let at = |i: usize, r: f64| format!("{:.1},{:.1}", corners[i % 6].0 * r, corners[i % 6].1 * r);
    let rim: String = (0..6).map(|i| at(i, 46.0) + " ").collect();
    let facets: String = (0..6)
        .map(|i| format!(r#"<polygon class="f{i}" points="{} {} {} {}"/>"#, at(i, 46.0), at(i + 1, 46.0), at(i + 1, 35.0), at(i, 35.0)))
        .collect();
    let gem = format!(r#"<svg class="rb-gem g0" viewBox="-50 -44 100 88"><polygon class="rim" points="{rim}"/>{facets}</svg>"#);
    let mut figures = String::new();
    for i in 0..many {
        let seed = first + i;
        // As tough as Medium and Hard have them.
        let made = only.map_or_else(|| board(3, seed), |style| board_of(3, style, &mut Rng::new(seed)));
        // With power-ups dealt.
        let start = Game::with_board(1, &made, Some(seed));
        let mut bricks: Vec<Option<Brick>> = start.bricks().to_vec();
        for (brick, row, x) in start.movers() {
            bricks[row * WIDTH + x as usize] = brick;
        }
        let drawn: String = (0..CELLS)
            .filter_map(|c| bricks[c].map(|b| face(b, made.paints[c], &gem, c % WIDTH, c / WIDTH)))
            .collect();
        figures += &format!(
            r#"<button aria-pressed="false" data-n="{seed}"><span class="board"><span>{drawn}</span></span><span class="name"><b>{seed}</b> {}</span></button>"#,
            STYLES[made.style].name
        );
    }
    let themes: String = THEMES
        .iter()
        .map(|t| format!(r#"<button data-t="{t}">{}{}</button>"#, t[..1].to_uppercase(), &t[1..]))
        .collect();
    let css = [
        css!("themes/dalliance.css"), css!("themes/amethyst.css"), css!("themes/ember.css"), css!("themes/ocean.css"),
        css!("themes/sage.css"), &css!("style.css").replace("@import", "/* */ @import"), css!("games/rubble.css"),
    ]
    .join("\n");
    let css = css.lines().filter(|l| !l.contains("@import")).collect::<Vec<_>>().join("\n");
    println!(
        r##"<!doctype html><html lang="en" data-theme="dalliance" data-mode="light"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Rubble boards</title><style>{css}
html, body {{ height: auto; overflow: auto; user-select: text; }}
header {{ position: sticky; top: 0; z-index: 9; display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 10px 14px; background: var(--bg); }}
header button {{ font: inherit; font-size: 14px; padding: 7px 11px; border: 0; border-radius: 9px; background: var(--card); color: var(--ink); cursor: pointer; }}
header button[aria-pressed="true"] {{ background: var(--ink); color: var(--card); }}
#picks {{ flex: 1 1 200px; min-width: 0; font: inherit; font-size: 14px; padding: 7px 11px; border: 1px solid var(--line); border-radius: 9px; background: var(--card); color: var(--ink); }}
main {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(min(210px, 44vw), 1fr)); gap: 14px; padding: 6px 14px 40px; }}
main button {{ display: block; padding: 6px; border: 0; border-radius: 12px; background: none; color: var(--ink); font: inherit; text-align: left; cursor: pointer; }}
main button[aria-pressed="true"] {{ background: var(--ink); color: var(--card); }}
.board {{ display: block; container-type: inline-size; border-radius: 8px; background: var(--open); overflow: hidden; }}
.board > span {{ display: block; position: relative; height: 60cqw; }}
.name {{ display: block; padding: 5px 4px 0; font-size: 13px; }}
</style></head><body>
<header>{themes}<button data-m>Dark</button><input id="picks" readonly aria-label="Picks" placeholder="Picks"></header><main class="rubble">{figures}</main>
<script>
const html = document.documentElement, picks = new Set();
const show = () => {{
  document.querySelectorAll("[data-t]").forEach(b => b.setAttribute("aria-pressed", b.dataset.t === html.dataset.theme));
  document.querySelector("[data-m]").setAttribute("aria-pressed", html.dataset.mode === "dark");
}};
document.querySelector("header").onclick = e => {{
  const b = e.target.closest("button");
  if (!b) return;
  if (b.dataset.t) html.dataset.theme = b.dataset.t;
  else html.dataset.mode = html.dataset.mode === "dark" ? "light" : "dark";
  show();
}};
document.querySelector("main").onclick = e => {{
  const b = e.target.closest("button");
  if (!b) return;
  const n = Number(b.dataset.n);
  picks.delete(n) || picks.add(n);
  b.setAttribute("aria-pressed", picks.has(n));
  document.querySelector("#picks").value = [...picks].join(", ");
}};
if (location.hash) [html.dataset.theme, html.dataset.mode] = location.hash.slice(1).split("-");
show();
</script></body></html>"##
    );
}
