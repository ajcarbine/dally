import "./shimmy.css";
import { appearanceButton } from "../appearance";
import { block as picture, MAIN, symbol } from "../blocks";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Shimmy } from "../wasm";

// The moves belong to the puzzle in play. Nothing is kept once it's gone.

const LEVELS = ["Easy", "Medium", "Hard", "Expert"]; // codes from the Rust core
const SIZES = ["4×4", "4×5", "5×5"];
const NAMES = ["Small", "Tall", "Wide", "Main"];

const SAVE_KEY = "dally.shimmy";
const OPTIONS_KEY = "dally.shimmy.options";
/** A press that strays less than this, in pixels, is a tap. */
const TAP_PX = 7;
/** How much nearer another way has to be before a drag switches to it, in squares. */
const SWITCH = 0.12;
/** How fast blocks go, in squares a second. Those far behind go faster. */
const SLIDE = 9;
const CHASE = 45;

const OPTIONS = {
  moves: { label: "Number of moves", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Next block, or slide the one picked up"],
  ["Space", "Pick up / put down"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New puzzle"],
];

interface Point {
  x: number;
  y: number;
}
/** Somewhere a block can get to in one move. The first is where it is. */
interface Stop extends Point {
  square: number;
  /** The one before it on the way there, as an index. */
  from: number;
}

const apart = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

/* ---------- Ways between stops ---------- */
// Stops branch out from the first, so each has one line that leads to it. A block is always
// somewhere on these lines, which is what keeps it from overlapping another.

/** The nearest place to `p` on the line that leads to stop `k`. */
function onLine(stops: Stop[], k: number, p: Point): Point {
  const [a, b] = [stops[stops[k].from], stops[k]];
  const t = Math.min(1, Math.max(0, (p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)));
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

/** The line nearest to `p`. It stays with `current` unless another is clearly nearer. */
function nearest(stops: Stop[], p: Point, current = 0) {
  let [best, least] = [0, Infinity];
  for (let k = 1; k < stops.length; k++) {
    const away = apart(onLine(stops, k, p), p) - (k === current ? SWITCH : 0);
    if (away < least) [best, least] = [k, away];
  }
  return best;
}

/** The stops on the way back from line `k` to the first. */
function back(stops: Stop[], k: number) {
  const out = [];
  while (k) out.push((k = stops[k].from));
  return out;
}

/** The stops to pass on the way from line `i` to line `j`. */
function between(stops: Stop[], i: number, j: number): Point[] {
  if (i === j) return [];
  const [out, home] = [[i, ...back(stops, i)], [j, ...back(stops, j)]];
  const meet = out.find((k) => home.includes(k))!;
  // Either line's own stop counts only if the other line is past it.
  const there = out.slice(0, out.indexOf(meet) + 1).filter((k) => k !== i || meet === i);
  const then = home.slice(0, home.indexOf(meet)).filter((k) => k !== j);
  return [...there, ...then.reverse()].map((k) => stops[k]);
}

/** The tray, `w` across and `h` down, with an opening `m` wide that starts at column `o`. */
function wallHtml(w: number, h: number, o: number, m: number) {
  const left = o ? `M${o} ${h + 0.125}H.1A.225 .225 0 0 1 -.125 ${h - 0.1}` : `M-.125 ${h + 0.25}`;
  const right = o + m < w ? `V${h - 0.1}A.225 .225 0 0 1 ${w - 0.1} ${h + 0.125}H${o + m}` : `V${h + 0.25}`;
  const arrows = Array.from({ length: m * 2 - 1 }, (_, i) => o + (i + 1) / 2);
  return `<svg class="sh-wall" viewBox="-.25 -.25 ${w + 0.5} ${h + 0.95}" aria-hidden="true">
      <path class="floor" d="M0 0H${w}V${h}H${o + m}V${h + 0.25}H${o}V${h}H0z"/>
      <path class="wall" d="${left}V.1A.225 .225 0 0 1 .1 -.125H${w - 0.1}A.225 .225 0 0 1 ${w + 0.125} .1${right}"/>
      <path class="way" d="${arrows.map((x) => `M${x - 0.15} ${h + 0.42}L${x} ${h + 0.54}L${x + 0.15} ${h + 0.42}`).join("")}"/>
    </svg>`;
}

export function mountShimmy(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game shimmy">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Shimmy</h1>
        <button class="btn sh-kind" data-act="kind" aria-haspopup="dialog" title="Size and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="sh-play">
        <div class="sh-stage">
          <div class="sh-frame">
            <p class="sh-count"></p>
            <div class="sh-tray">
              <div class="sh-board" role="group" tabindex="0"></div>
            </div>
          </div>
        </div>
        <div class="sh-panel">
          ${messageHtml}
          <div class="sh-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, `<button class="btn" data-act="restart">Start over</button>`, KEYS)}
      <dialog class="options sh-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="segmented" role="group" aria-label="Size">${SIZES.map((size, k) => `<button data-size="${k}">${size}</button>`).join("")}</div>
          <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".shimmy");
  const boardEl = $(".sh-board");
  const countEl = $(".sh-count");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.sh-new)");
  const newDialog = $<HTMLDialogElement>(".sh-new");
  const trayEl = $(".sh-tray");
  const kindBtn = $(".sh-kind");
  const [undoBtn, redoBtn, hintBtn, newBtn] = ["undo", "redo", "hint", "new"].map((act) => $<HTMLButtonElement>(`[data-act="${act}"]`));
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Shimmy;
  let kinds: Uint8Array = new Uint8Array();
  /** The tray's squares across and down, and where the main block is once it's out. */
  let [W, H, OUT] = [0, 0, 0];
  /** Squares across and down, by kind. */
  let shapes: number[][] = [];
  let cursor: Point = { x: 0, y: 0 }; // the square the arrow keys are on
  let keys = false; // show the cursor only while the keyboard is in use
  /** The block that arrows slide, or that a tap on a free square does. */
  let picked = -1;
  let hint: { block: number; to: number } | null = null;

  /* ---------- Where things are ---------- */
  const point = (square: number): Point => ({ x: square % W, y: Math.floor(square / W) });

  function stopsOf(block: number): Stop[] {
    const flat = game.slides(block);
    return Array.from({ length: flat.length / 2 }, (_, k) => ({ ...point(flat[k * 2]), square: flat[k * 2], from: flat[k * 2 + 1] }));
  }

  /** Whether this is out through the opening. For other blocks, the same number is in the tray. */
  const isOut = (block: number, square: number) => kinds[block] === MAIN && square === OUT;

  const covers = (kind: number, at: Point, { x, y }: Point) => x >= at.x && x < at.x + shapes[kind][0] && y >= at.y && y < at.y + shapes[kind][1];

  function blockAt(p: Point) {
    const places = game.places();
    return places.findIndex((at, i) => covers(kinds[i], point(at), p));
  }

  /* ---------- Motion ---------- */
  let els: HTMLElement[] = [];
  /** Where each block is drawn. */
  let drawn: Point[] = [];
  /** Where each moving block still has to go, in order. */
  const routes = new Map<number, { way: Point[]; speed: number }>();
  let frame = 0;
  let last = 0;

  function draw(i: number, { x, y }: Point) {
    drawn[i] = { x, y };
    els[i].style.setProperty("--x", String(x));
    els[i].style.setProperty("--y", String(y));
  }

  /** Move a block through each of these in turn. */
  function go(i: number, way: Point[], speed = SLIDE) {
    if (still.matches) {
      routes.delete(i);
      return draw(i, way[way.length - 1]);
    }
    routes.set(i, { way: [...way], speed });
    if (!frame) {
      last = performance.now();
      frame = requestAnimationFrame(tick);
    }
  }

  function tick(now: number) {
    const passed = Math.min(0.05, Math.max(0, now - last) / 1000);
    last = now;
    routes.forEach(({ way, speed }, i) => {
      let left = 0;
      way.forEach((p, k) => (left += apart(k ? way[k - 1] : drawn[i], p)));
      let reach = (speed + left * 12) * passed;
      while (way.length) {
        const here = drawn[i];
        const away = apart(here, way[0]);
        if (away > reach) {
          draw(i, { x: here.x + ((way[0].x - here.x) * reach) / away, y: here.y + ((way[0].y - here.y) * reach) / away });
          return;
        }
        reach -= away;
        draw(i, way.shift()!);
      }
      routes.delete(i);
    });
    frame = routes.size ? requestAnimationFrame(tick) : 0;
  }

  /** Finish whatever's still moving. */
  function settle() {
    routes.forEach(({ way }, i) => draw(i, way[way.length - 1]));
    routes.clear();
  }

  /** Bring every block to where it is in the game, after undo and the like. */
  function catchUp() {
    settle();
    const moved = [...game.places()].map((square, i) => ({ i, square })).filter(({ i, square }) => apart(drawn[i], point(square)) > 0.01);
    for (const { i, square } of moved) {
      // Back the way it came, if it was only one.
      const stops = moved.length === 1 ? stopsOf(i) : [];
      const was = stops.findIndex((s) => apart(s, drawn[i]) < 0.01 || (isOut(i, s.square) && drawn[i].y > s.y));
      go(i, was > 0 ? back(stops, was).map((k) => stops[k]) : [point(square)]);
    }
  }

  /** It can't move, or it's not clear where to. */
  function deny(i: number) {
    if (!still.matches) els[i].firstElementChild!.animate({ translate: ["0", "-3px", "3px", "-2px", "0"] }, { duration: 220 });
  }

  /* ---------- Board ---------- */
  function build() {
    const [w, h, across, down, opening, out] = game.tray();
    [W, H, OUT] = [w, h, out];
    shapes = [[1, 1], [1, 2], [2, 1], [across, down]];
    $(".sh-frame").style.cssText = `--across:${w};--down:${h}`;
    trayEl.querySelector(".sh-wall")?.remove();
    trayEl.insertAdjacentHTML("afterbegin", wallHtml(w, h, opening, across));
    boardEl.setAttribute("aria-label", `Shimmy board, ${w} across and ${h} down, opening below ${across > 1 ? `columns ${opening + 1} and ${opening + 2}` : `column ${opening + 1}`}`);
    routes.clear();
    drawn = [];
    els = Array.from(kinds, (kind, i) => {
      const el = document.createElement("div");
      el.id = `sh${i}`;
      el.setAttribute("role", "button");
      el.style.cssText = `--w:${shapes[kind][0]};--h:${shapes[kind][1]};--d:${i * 18}ms`;
      el.innerHTML = picture(symbol(kind, shapes[MAIN]));
      return el;
    });
    boardEl.replaceChildren(...els);
    game.places().forEach((square, i) => draw(i, point(square)));
  }

  const directions = (block: number, stops: Stop[]) =>
    stops
      .slice(1)
      .filter((s) => s.from === 0 || isOut(block, s.square))
      .map((s) => (isOut(block, s.square) ? "out" : s.x < stops[0].x ? "left" : s.x > stops[0].x ? "right" : s.y < stops[0].y ? "up" : "down"));
  /** The main one's shape is different from one puzzle to the next. */
  const blockName = (block: number) => `${NAMES[kinds[block]]} block${kinds[block] === MAIN ? `, ${shapes[MAIN].join(" by ")}` : ""}`;
  function placeName(block: number, square: number) {
    const { x, y } = point(square);
    return isOut(block, square) ? "out" : `row ${y + 1}, column ${x + 1}`;
  }

  function paint() {
    const solved = game.solved;
    const places = game.places();
    const current = keys ? blockAt(cursor) : -1;
    els.forEach((el, i) => {
      let cls = "sh-block";
      if (drag?.block === i && drag.moved) cls += " held";
      if (picked === i) cls += " picked";
      if (hint?.block === i) cls += " key";
      else if (hint) cls += " dim";
      if (solved && kinds[i] === MAIN) cls += " out";
      if (!solved && current === i) cls += " cursor";
      // Left alone if it's the same, so nothing on it starts again.
      if (el.className !== cls) el.className = cls;
      const ways = solved ? [] : directions(i, stopsOf(i));
      el.setAttribute("aria-label", `${blockName(i)}, ${placeName(i, places[i])}${isOut(i, places[i]) ? "" : ways.length ? `, can go ${ways.join(" or ")}` : ", can't move"}`);
      el.setAttribute("aria-pressed", String(picked === i));
    });

    boardEl.querySelectorAll(".sh-mark").forEach((m) => m.remove());
    const mark = (cls: string, { x, y }: Point, [w, h]: number[]) => {
      const m = document.createElement("i");
      m.className = `sh-mark ${cls}`;
      m.style.cssText = `--x:${x};--y:${y};--w:${w};--h:${h}`;
      boardEl.append(m);
    };
    if (hint) mark("goal", point(hint.to), shapes[kinds[hint.block]]);
    if (picked >= 0) {
      // A dot on each free square that a tap can send it to.
      const ends = stopsOf(picked).slice(1);
      for (let square = 0; square < W * H; square++) {
        const p = point(square);
        if (blockAt(p) < 0 && ends.some((s) => covers(kinds[picked], s, p))) mark("free", p, [1, 1]);
      }
    }

    const count = `${game.moves} ${game.moves === 1 ? "move" : "moves"}`;
    const best = game.moves === game.fewest ? "the fewest possible" : `${game.fewest} is the fewest possible`;
    countEl.textContent = !options.moves ? "" : solved ? `${count}, ${best}` : count;
    boardEl.classList.toggle("solved", solved);
    const main = kinds.indexOf(MAIN);
    trayEl.classList.toggle("ready", stopsOf(main).slice(1).some((s) => isOut(main, s.square)));
    const active = blockAt(cursor);
    if (active >= 0) boardEl.setAttribute("aria-activedescendant", `sh${active}`);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = solved;
    newBtn.classList.toggle("primary", solved);
    screen.classList.toggle("left", options.left);
  }

  /** Drop whatever was being pointed out. */
  function quiet() {
    hint = null;
    say("");
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function load(): Shimmy | undefined {
    try {
      return Shimmy.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  function open(next: Shimmy) {
    drag = null;
    game?.free();
    game = next;
    kinds = game.kinds();
    picked = -1;
    quiet();
    build();
    cursor = point(game.places()[kinds.indexOf(MAIN)]);
    kindBtn.innerHTML = `<span>${SIZES[game.size]} ${LEVELS[game.level]}</span>${icons.back}`;
    paint();
    persist();
  }

  function newGame(size = game.size, level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.solved ? game.save() : null;
    open(new Shimmy(size, level, ...randomSeed()));
    if (previous) {
      announce("New puzzle");
      say("", {
        label: "Restore last puzzle",
        run: () => {
          const old = Shimmy.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- New puzzle ---------- */
  let next = { size: 0, level: 0 };

  function paintNext() {
    for (const part of ["size", "level"] as const) {
      newDialog.querySelectorAll(`[data-${part}]`).forEach((b, k) => b.setAttribute("aria-pressed", String(k === next[part])));
    }
  }

  function choose() {
    next = { size: game.size, level: game.level };
    paintNext();
    newDialog.showModal();
  }

  /* ---------- Moves ---------- */
  function changed(sound: Sound) {
    quiet();
    if (game.solved) {
      picked = -1;
      say("Solved!");
      play("win");
      const main = kinds.indexOf(MAIN);
      const at = point(game.places()[main]);
      go(main, [...(routes.get(main)?.way ?? []), at, { x: at.x, y: H + 0.6 }], 5);
    }
    play(sound);
    paint();
    if (game.solved && options.moves) announce(countEl.textContent!);
    persist();
  }

  /** Slide a block to one of its stops, from wherever it's drawn. */
  function slide(block: number, stops: Stop[], k: number) {
    const line = drag?.block === block ? nearest(stops, drawn[block]) : k;
    const way = drag?.block === block ? between(stops, line, k) : back(stops, k).reverse().slice(1).map((s) => stops[s]);
    go(block, [...way, stops[k]]);
    if (!k || !game.slide(block, stops[k].square)) return;
    if (keys) {
      cursor = stops[k];
      announce(placeName(block, stops[k].square));
    }
    changed("slide");
  }

  function step(move: () => boolean) {
    if (drag || !move()) return;
    picked = -1;
    catchUp();
    changed("undo");
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  function pick(block: number) {
    picked = block;
    quiet();
    paint();
  }

  /** The nearest stop that has the block on this square. */
  const stopOver = (block: number, stops: Stop[], p: Point) => stops.findIndex((s, k) => k > 0 && covers(kinds[block], s, p));

  function tap(p: Point) {
    const block = blockAt(p);
    if (block < 0) {
      if (picked < 0) return;
      const [was, stops] = [picked, stopsOf(picked)];
      const k = stopOver(was, stops, p);
      picked = -1;
      return k > 0 ? slide(was, stops, k) : paint();
    }
    if (picked === block) return pick(-1);
    const stops = stopsOf(block);
    // With a clear way out, a tap takes the main block there.
    const exit = stops.findIndex((s) => isOut(block, s.square));
    const only = exit > 0 ? exit : stops.length === 2 ? 1 : 0;
    if (only) {
      picked = -1;
      return slide(block, stops, only);
    }
    if (stops.length < 2) deny(block);
    // With more than one place to go, it's picked up, and the next tap says where.
    pick(stops.length < 2 ? -1 : block);
  }

  /* ---------- Hint ---------- */
  function nextHint() {
    if (game.solved || drag) return;
    if (hint) {
      const { block, to } = hint;
      const stops = stopsOf(block);
      picked = -1;
      return slide(block, stops, stops.findIndex((s) => s.square === to));
    }
    const found = game.hint();
    if (!found) return;
    picked = -1;
    hint = { block: found[0], to: found[1] };
    say("", { label: "Slide", run: nextHint }, {
      label: "Dismiss hint",
      dismiss: true,
      run: () => {
        quiet();
        paint();
      },
    });
    announce(`${blockName(hint.block)}, ${placeName(hint.block, game.places()[hint.block])}, ${isOut(hint.block, hint.to) ? "" : "to "}${placeName(hint.block, hint.to)}`);
    paint();
  }

  /* ---------- Pointer ---------- */
  let drag: { id: number; block: number; stops: Stop[]; x: number; y: number; from: Point; line: number; moved: boolean } | null = null;

  /** Where the pointer is, in squares. */
  function pointer(e: PointerEvent): Point {
    const r = boardEl.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * W, y: ((e.clientY - r.top) / r.height) * H };
  }
  const squareOf = ({ x, y }: Point): Point => ({ x: Math.floor(x), y: Math.floor(y) });

  boardEl.addEventListener("pointerdown", (e) => {
    if (drag || e.button !== 0 || !e.isPrimary || game.solved) return;
    keys = false;
    settle();
    const p = pointer(e);
    const block = blockAt(squareOf(p));
    if (block < 0) return tap(squareOf(p));
    boardEl.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, block, stops: stopsOf(block), x: e.clientX, y: e.clientY, from: p, line: 0, moved: false };
    paint();
  });

  boardEl.addEventListener("pointermove", (e) => {
    if (keys) {
      keys = false;
      paint();
    }
    if (!drag || e.pointerId !== drag.id) return;
    const { block, stops } = drag;
    if (!drag.moved) {
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < TAP_PX) return;
      drag.moved = true;
      if (picked !== block) picked = -1;
      if (hint) quiet();
      if (stops.length < 2) deny(block);
      paint();
    }
    if (stops.length < 2) return;
    const p = pointer(e);
    const wanted = { x: stops[0].x + p.x - drag.from.x, y: stops[0].y + p.y - drag.from.y };
    drag.line = nearest(stops, wanted, drag.line);
    const to = onLine(stops, drag.line, wanted);
    // Only the drag leans toward its line. Where the block is drawn has to be exact, or it cuts corners.
    const way = between(stops, nearest(stops, drawn[block]), drag.line);
    // On the same line, it's right under the finger. Around a corner, it hurries to catch up.
    if (way.length || routes.has(block)) go(block, [...way, to], CHASE);
    else draw(block, to);
  });

  function drop() {
    if (!drag) return;
    const { block, stops, line, moved } = drag;
    if (moved && line) {
      const route = routes.get(block)?.way;
      const to = route ? route[route.length - 1] : drawn[block];
      const k = apart(to, stops[line]) < 0.5 ? line : stops[line].from;
      if (k) picked = -1;
      slide(block, stops, k);
    }
    drag = null;
    paint();
  }
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { from, moved } = drag;
    if (moved) return drop();
    drag = null;
    tap(squareOf(from));
  });
  boardEl.addEventListener("pointercancel", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { block, stops, line } = drag;
    if (line) slide(block, stops, 0);
    drag = null;
    paint();
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".sh-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-size], [data-level]");
    if (!t) return;
    for (const part of ["size", "level"] as const) {
      if (t.dataset[part]) {
        next[part] = Number(t.dataset[part]);
        return paintNext();
      }
    }
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "kind": choose(); break;
      case "start":
        newDialog.close();
        newGame(next.size, next.level);
        break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": nextHint(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        step(() => game.restart());
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, paint);

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function arrow([dx, dy]: [number, number]) {
    if (picked >= 0) {
      settle();
      const stops = stopsOf(picked);
      const k = stops.findIndex((s, i) => i > 0 && s.x === stops[0].x + dx && s.y === stops[0].y + dy);
      return k > 0 ? slide(picked, stops, k) : deny(picked);
    }
    // The first press only shows where the cursor is.
    if (keys) {
      const from = blockAt(cursor);
      let next = cursor;
      do next = { x: (next.x + dx + W) % W, y: (next.y + dy + H) % H };
      while (blockAt(next) < 0 || (blockAt(next) === from && (next.x !== cursor.x || next.y !== cursor.y)));
      cursor = next;
    }
    keys = true;
    paint();
  }

  function onKey(e: KeyboardEvent) {
    if (dialog.open || newDialog.open || e.altKey || drag) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button")) return;
    if (ARROWS[k]) {
      if (!game.solved) arrow(ARROWS[k]);
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case " ":
      case "Enter": {
        if (game.solved) break;
        const block = blockAt(cursor);
        if (keys && block >= 0) {
          const stuck = stopsOf(block).length < 2;
          if (stuck && picked !== block) {
            deny(block);
            announce("Can't move");
            break;
          }
          announce(picked === block ? "Put down" : "Picked up");
          pick(picked === block ? -1 : block);
        }
        keys = true;
        paint();
        break;
      }
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        quiet();
        pick(-1);
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  const saved = load();
  open(saved && !saved.solved ? saved : new Shimmy(saved?.size ?? 1, saved?.level ?? 0, ...randomSeed()));

  return () => {
    cancelAnimationFrame(frame);
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
