import "./mahjong.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { play, type Sound } from "../sound";
import { face, FLOWERS, NAMES, SEASONS } from "../tiles";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { Mahjong, randomSeed } from "../wasm";

// No timer, score, or count of moves: only the board in play is saved.

const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const WIDE = "(min-width: 760px), (orientation: landscape) and (max-height: 520px)"; // as in mahjong.css

const SAVE_KEY = "dally.mahjong";
const OPTIONS_KEY = "dally.mahjong.options";

const OPTIONS = {
  dim: { label: "Dim tiles that aren't free", on: false },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move between free tiles"],
  ["Space", "Select or match"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New board"],
];

/* ---------- Shapes ---------- */
// A tile's height and thickness, for a width of 1. Each layer sits up and to the left of the
// one below by as much as a tile is thick, so its right and bottom sides show.
const TALL = 1.34, THICK = 0.13;
const MAX_WIDTH = 84;
/** Shapes that would have smaller tiles than this aren't offered, if others fit better. */
const READABLE = 34;
/** The most tiles across for a shape to suit a phone held upright. */
const NARROW = 9;

interface Spot {
  x: number;
  y: number;
  z: number;
}

/** From the Rust core, where x and y count half tiles. */
const readSpots = (data: Uint8Array): Spot[] =>
  Array.from({ length: data.length / 3 }, (_, i) => ({ x: data[i * 3] / 2, y: data[i * 3 + 1] / 2, z: data[i * 3 + 2] }));

/** Where a stack's edges are, for tiles of this size. */
function bounds(spots: Spot[], w: number, h: number, d: number) {
  const xs = spots.map(({ x, z }) => x * w - z * d), ys = spots.map(({ y, z }) => y * h - z * d);
  const left = Math.min(...xs), top = Math.min(...ys);
  return { left, top, width: Math.max(...xs) + w + d - left, height: Math.max(...ys) + h + d - top };
}

/** Back to front, so each tile covers the sides of those above it and to its left. */
const drawn = (spots: Spot[]) => spots.map((_, i) => i).sort((a, b) => {
  const s = spots[a], t = spots[b];
  return s.z - t.z || s.x + s.y - t.x - t.y;
});

/** Whole pixels, for the largest tiles that fit. */
function tileSize(spots: Spot[], width: number, height: number) {
  const unit = bounds(spots, 1, TALL, THICK);
  let w = Math.floor(Math.min(MAX_WIDTH, width / unit.width, height / unit.height)) + 1;
  for (;;) {
    w = Math.max(8, w - 1);
    const h = Math.round(w * TALL), d = Math.max(2, Math.round(w * THICK));
    const box = bounds(spots, w, h, d);
    if (w === 8 || (box.width <= width && box.height <= height)) return { w, h, d, box };
  }
}

interface Shape {
  name: string;
  spots: Spot[];
  /** The easiest level it has few enough tiles for. */
  lowest: number;
  tall: boolean;
}

const readShapes = (): Shape[] =>
  Mahjong.shapes().map((name, i) => {
    const spots = readSpots(Mahjong.shapeSpots(i));
    return { name, spots, lowest: Mahjong.lowestLevel(i), tall: Math.max(...spots.map((s) => s.x)) + 1 <= NARROW };
  });

/** A stack without its faces, lighter toward the top. */
function picture(spots: Spot[]) {
  const { left, top, width, height } = bounds(spots, 1, TALL, 0.16);
  const layers = Math.max(...spots.map((s) => s.z));
  const tiles = drawn(spots).map((i) => {
    const { x, y, z } = spots[i];
    return `<rect x="${(x - z * 0.16).toFixed(2)}" y="${(y * TALL - z * 0.16).toFixed(2)}" width="1" height="${TALL}" rx=".14" style="--l:${layers - z}"/>`;
  });
  return `<svg class="mj-picture" viewBox="${left - 0.1} ${top - 0.1} ${width + 0.2} ${height + 0.2}" aria-hidden="true">${tiles.join("")}</svg>`;
}

export function mountMahjong(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;
  const shapes = readShapes();

  root.innerHTML = `
    <main class="screen game mahjong">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Mahjong Solitaire</h1>
        <button class="btn mj-kind" data-act="kind" aria-haspopup="dialog" title="Shape and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="mj-play">
        <div class="mj-stage">
          <div class="mj-board" role="application" tabindex="0" aria-label="Mahjong board"></div>
        </div>
        <div class="mj-panel">
          ${messageHtml}
          <div class="mj-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(
        OPTIONS,
        `<button class="btn" data-act="restart">Start over</button>
         <ul class="mj-legend">
           <li>${[0, 1, 2, 3].map((k) => `<i>${face(FLOWERS + k)}</i>`).join("")} Any two flowers match</li>
           <li>${[0, 1, 2, 3].map((k) => `<i>${face(SEASONS + k)}</i>`).join("")} Any two seasons match</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options mj-new" aria-label="New board">
        <div class="options-sheet">
          <header><h2>New board</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="mj-shapes" role="group" aria-label="Shape"></div>
          <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".mahjong");
  const stageEl = $(".mj-stage");
  const boardEl = $(".mj-board");
  const say = messageStrip(root);
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.mj-new)");
  const newDialog = $<HTMLDialogElement>(".mj-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, newBtn] = ["undo", "redo", "hint", "new"].map(button);
  const kindBtn = button("kind");
  const wide = matchMedia(WIDE);
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Mahjong;
  let spots: Spot[] = [];
  let faces: Uint8Array = new Uint8Array();
  let tiles: HTMLElement[] = [];
  let free = new Set<number>();
  let picked = -1;
  let hint: number[] = [];
  let cursor = -1; // where the arrow keys are
  let keys = false; // show the cursor only while the keyboard is in use

  /* ---------- Board ---------- */
  function build() {
    const layers = Math.max(...spots.map((s) => s.z));
    tiles = spots.map(({ x, y, z }, i) => {
      const el = document.createElement("div");
      el.dataset.tile = String(i);
      el.innerHTML = face(faces[i]);
      for (const [name, value] of Object.entries({ x, y, z, l: layers - z })) el.style.setProperty(`--${name}`, String(value));
      return el;
    });
    drawn(spots).forEach((i, n) => (tiles[i].style.zIndex = String(n + 1)));
    boardEl.replaceChildren(...tiles);
  }

  function fit() {
    if (!spots.length) return;
    const { w, h, d, box } = tileSize(spots, stageEl.clientWidth, stageEl.clientHeight);
    boardEl.style.width = `${box.width}px`;
    boardEl.style.height = `${box.height}px`;
    for (const [name, value] of Object.entries({ w, h, d, left: -box.left, top: -box.top })) boardEl.style.setProperty(`--${name}`, `${value}px`);
  }

  function paint() {
    const left = new Set(game.left());
    free = new Set(game.freeTiles());
    const won = game.won;
    tiles.forEach((el, i) => {
      let cls = "mj-tile";
      if (!left.has(i)) cls += " gone";
      else if (!free.has(i)) cls += " shut";
      if (i === picked) cls += " picked";
      if (hint.includes(i)) cls += " hint";
      if (keys && i === cursor) cls += " cursor";
      if (el.className !== cls) el.className = cls;
    });
    // The board is empty by then, so something blooms in its place.
    const bloom = boardEl.querySelector(".mj-bloom");
    if (won && !bloom) {
      boardEl.insertAdjacentHTML("beforeend", `<div class="mj-bloom">${[0, 1, 2, 3].map((k) => `<i style="--k:${k}">${face(FLOWERS + k)}</i>`).join("")}</div>`);
    } else if (!won) bloom?.remove();
    boardEl.classList.toggle("dim", options.dim);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = won;
    newBtn.classList.toggle("primary", won);
    screen.classList.toggle("left", options.left);
  }

  function paintKind() {
    const shape = shapes[game.shape ?? -1];
    kindBtn.innerHTML = `${picture(spots)}<span>${shape?.name ?? "Board"} <span>${LEVELS[game.level]}</span></span>${icons.back}`;
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function load(): Mahjong | undefined {
    try {
      return Mahjong.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  function open(next: Mahjong) {
    game?.free();
    game = next;
    spots = readSpots(game.spots());
    faces = game.faces();
    picked = cursor = -1;
    hint = [];
    build();
    paint(); // before anything is measured, or tiles already gone would fade out again
    fit();
    paintKind();
    comment();
    persist();
  }

  const deal = (shape: number, level: number) => new Mahjong(shape, level, ...randomSeed());

  function newGame(shape = game.shape ?? offered()[0], level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.won ? game.save() : null;
    open(deal(shape, level));
    play("tiles");
    if (!previous) return;
    announce("New board");
    say("", {
      label: "Restore last board",
      run: () => {
        const old = Mahjong.load(previous);
        if (old) open(old);
      },
    });
  }

  /* ---------- New board ---------- */
  let pick = { shape: 0, level: 0 };

  /** Shapes with tiles large enough to read on this screen, those that suit it best first. */
  function offered() {
    const size = (s: Shape) => tileSize(s.spots, stageEl.clientWidth, stageEl.clientHeight).w;
    const sizes = shapes.map(size);
    const enough = Math.min(READABLE, 0.9 * Math.max(...sizes));
    const suits = (i: number) => Number(shapes[i].tall !== wide.matches);
    return shapes.map((_, i) => i).filter((i) => sizes[i] >= enough).sort((a, b) => suits(b) - suits(a) || a - b);
  }

  /** Large shapes have too many tiles to be easy. */
  const pickedLevel = () => Math.max(pick.level, shapes[pick.shape].lowest);

  function paintPick() {
    root.querySelectorAll<HTMLElement>("[data-shape]").forEach((b) => b.setAttribute("aria-pressed", String(Number(b.dataset.shape) === pick.shape)));
    root.querySelectorAll<HTMLButtonElement>("[data-level]").forEach((b, k) => {
      b.disabled = k < shapes[pick.shape].lowest;
      b.setAttribute("aria-pressed", String(k === pickedLevel()));
    });
  }

  function choose() {
    const list = offered();
    const now = game.shape ?? list[0];
    if (!list.includes(now)) list.unshift(now);
    pick = { shape: now, level: game.level };
    $(".mj-shapes").innerHTML = list
      .map((i) => `<button data-shape="${i}">${picture(shapes[i].spots)}${shapes[i].name}</button>`)
      .join("");
    paintPick();
    newDialog.showModal();
  }

  /* ---------- Moves ---------- */
  /** What there is to say about the board as it stands. */
  function comment() {
    if (game.won) say("Cleared!");
    else if (game.stuck) say("No moves left", { label: "Go back", run: rewind });
    else say("");
  }

  function changed(ok: boolean, sound: Sound = "match") {
    if (!ok) return false;
    play(sound);
    if (game.won) play("win");
    picked = -1;
    hint = [];
    paint();
    if (keys && !free.has(cursor)) cursor = nearest(cursor);
    if (keys) paint();
    comment();
    persist();
    return true;
  }

  function deny(i: number) {
    if (still.matches) return;
    tiles[i].firstElementChild!.animate(
      [{ transform: "none" }, { transform: "translateX(-8%)" }, { transform: "translateX(8%)" }, { transform: "none" }],
      { duration: 180 },
    );
  }

  /** Select a tile, or take it with the one selected if they match. */
  function tap(i: number) {
    if (!free.has(i)) {
      announce("Not free");
      return deny(i);
    }
    if (hint.length && !hint.includes(i)) quiet();
    if (picked >= 0 && picked !== i && changed(game.play(picked, i))) return announce(`${NAMES[faces[i]]}, matched`);
    picked = picked === i ? -1 : i;
    play("tile");
    announce(`${NAMES[faces[i]]}, ${picked < 0 ? "not selected" : "selected"}`);
    paint();
  }

  const undo = () => changed(game.undo(), "undo");
  const redo = () => changed(game.redo(), "undo");

  /* ---------- Help ---------- */
  function rewind() {
    if (changed(game.rewind(), "undo")) say("You can still clear it from here");
  }

  function quiet() {
    hint = [];
    comment();
  }

  /** Back to how things were before asking. */
  const dismiss = {
    label: "Dismiss hint",
    dismiss: true,
    run: () => {
      quiet();
      paint();
    },
  };

  function nextHint() {
    if (game.won) return;
    if (hint.length) return void changed(game.play(hint[0], hint[1]));
    const found = game.hint();
    picked = -1;
    if (!found) {
      say("Can't find a way to clear it from here", { label: "Go back", run: rewind }, dismiss);
      return paint();
    }
    hint = [...found];
    const [a, b] = hint.map((i) => faces[i]);
    say(a === b ? NAMES[a] : a < SEASONS ? "Two flowers" : "Two seasons", { label: "Match", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  boardEl.addEventListener("click", (e) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-tile]");
    keys = false;
    if (el) return tap(Number(el.dataset.tile));
    picked = -1;
    paint();
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".mj-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-shape], [data-level]");
    if (!t) return;
    if (t.dataset.shape) pick.shape = Number(t.dataset.shape);
    if (t.dataset.level) pick.level = Number(t.dataset.level);
    if (t.dataset.shape || t.dataset.level) return paintPick();
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "kind": choose(); break;
      case "start":
        newDialog.close();
        newGame(pick.shape, pickedLevel());
        break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": nextHint(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        changed(game.restart(), "tiles");
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, paint);
  const resized = new ResizeObserver(fit);
  resized.observe(stageEl);

  /* ---------- Keyboard ---------- */
  /** The middle of a tile's face, in tile widths. */
  const middle = (i: number) => ({ x: spots[i].x - spots[i].z * THICK, y: spots[i].y * TALL - spots[i].z * THICK });

  /** The closest free tile to `from`, or the closest one that way. */
  function nearest(from: number, dx = 0, dy = 0) {
    if (from < 0) return Math.min(...free);
    const a = middle(from);
    let best = -1, least = Infinity;
    for (const i of free) {
      if (i === from) continue;
      const b = middle(i), x = b.x - a.x, y = b.y - a.y;
      const along = x * dx + y * dy, across = Math.abs(x * dy) + Math.abs(y * dx);
      if ((dx || dy) && along < 0.3) continue;
      const far = dx || dy ? along + 2 * across : Math.hypot(x, y);
      if (far < least) [best, least] = [i, far];
    }
    return best < 0 ? from : best;
  }

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function onKey(e: KeyboardEvent) {
    if (dialog.open || newDialog.open || e.altKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button")) return;

    const move = ARROWS[k];
    if (move) {
      if (free.size) {
        // The first press only shows where the cursor is.
        if (!free.has(cursor)) cursor = nearest(cursor);
        else if (keys) cursor = nearest(cursor, ...move);
        keys = true;
        announce(`${NAMES[faces[cursor]]}${cursor === picked ? ", selected" : ""}`);
        paint();
      }
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case " ":
      case "Enter":
        if (free.has(cursor)) {
          keys = true;
          tap(cursor);
        }
        break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        picked = -1;
        paint();
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  const saved = load();
  open(saved && !saved.won ? saved : deal(saved?.shape ?? offered()[0], saved?.level ?? 0));

  return () => {
    resized.disconnect();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
