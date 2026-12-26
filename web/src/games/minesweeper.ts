import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { play } from "../sound";
import { Minesweeper, randomSeed } from "../wasm";

// Cell codes from the Rust core.
const HIDDEN = 9, FLAG = 10, MINE = 11, EXPLODED = 12, WRONG = 13;
const READY = 0, PLAYING = 1, WON = 2, LOST = 3;

type Diff = "easy" | "medium" | "hard";
const DIFFS: Record<Diff, { label: string; long: number; short: number; mines: number }> = {
  easy: { label: "Easy", long: 9, short: 9, mines: 10 },
  medium: { label: "Medium", long: 16, short: 16, mines: 40 },
  hard: { label: "Hard", long: 30, short: 16, mines: 99 },
};

const SAVE_KEY = "dally.minesweeper.v1";
const LONG_PRESS_MS = 340;
const SWEEP = 9; // opening this many squares or more has a sound of its own
const MIN_CELL = 12, MAX_CELL = 48;
const RESHAPE_BELOW = 24; // Hard changes shape rather than have smaller squares than this
// Phones, upright or sideways, get flat tiles and thin gaps. It goes by screen, not square, so every difficulty looks alike.
const phone = matchMedia("(max-width: 520px), (max-height: 480px)");

const gapFor = (cell: number) => (phone.matches ? 1 : Math.max(2, cell * 0.08));

/** The largest square, in pixels, that fits a whole board in the space. */
function cellFor(w: number, h: number, W: number, H: number) {
  for (let cell = MAX_CELL; cell > MIN_CELL; cell--) {
    // Gaps between squares, plus three on each side as padding.
    const span = (n: number) => n * cell + (n + 5) * gapFor(cell);
    if (span(w) <= W && span(h) <= H) return cell;
  }
  return MIN_CELL;
}

// Older saves also carry elapsed, hints, and rescues; restore() ignores them.
interface Saved {
  diff: Diff;
  data: string;
}

export function mountMinesweeper(root: HTMLElement): () => void {
  root.innerHTML = `
    <main class="screen game minesweeper">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Minesweeper</h1>
        <span class="chip mines" title="Mines left">${icons.mineChip}<span data-out="mines">0</span></span>
        <div class="segmented" role="group" aria-label="Difficulty">
          ${Object.entries(DIFFS).map(([k, d]) => `<button data-diff="${k}">${d.label}</button>`).join("")}
        </div>
        ${appearanceButton}
      </div>
      <div class="stage">
        <div class="board" role="grid" tabindex="0" aria-label="Minefield"></div>
        <div class="sr-only" role="status" data-out="status"></div>
      </div>
      <div class="toolbar">
        <button class="btn" data-act="undo" title="Undo (U)">${icons.undo}<span class="label">Undo</span></button>
        <button class="btn" data-act="hint" title="Hint (H)">${icons.hint}<span class="label">Hint</span></button>
        <button class="btn" data-act="mines" title="Show mines (M)" hidden>${icons.mineChip}<span class="label">Show mines</span></button>
        <button class="btn" data-act="flag" title="Flag mode (F)" aria-pressed="false">${icons.flagOutline}<span class="label">Flag mode</span></button>
        <button class="btn primary" data-act="new" title="New game (N)">${icons.refresh}<span class="label">New game</span></button>
      </div>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const stage = $(".stage");
  const boardEl = $(".board");
  const minesOut = $('[data-out="mines"]');
  const statusOut = $('[data-out="status"]');
  const undoBtn = $<HTMLButtonElement>('[data-act="undo"]');
  const hintBtn = $<HTMLButtonElement>('[data-act="hint"]');
  const minesBtn = $<HTMLButtonElement>('[data-act="mines"]');
  const flagBtn = $<HTMLButtonElement>('[data-act="flag"]');

  let diff: Diff = "easy";
  let game!: Minesweeper;
  let shown: Uint8Array = new Uint8Array(0); // board codes currently in the DOM
  let cells: HTMLDivElement[] = [];
  let flagMode = false;
  let cursor = -1;
  let hintTimer: number | undefined;
  let minesShown = false; // asked for, after hitting one

  /* ---------- Persistence ---------- */
  function persist() {
    const saved: Saved = { diff, data: toB64(game.save()) };
    localStorage.setItem(SAVE_KEY, JSON.stringify(saved));
  }
  function restore(): boolean {
    try {
      const saved: Saved = JSON.parse(localStorage.getItem(SAVE_KEY) ?? "null");
      if (!saved || !DIFFS[saved.diff]) return false;
      diff = saved.diff;
      const g = Minesweeper.load(fromB64(saved.data));
      if (!g) return false;
      game = g;
      return true;
    } catch {
      return false;
    }
  }

  /* ---------- Board setup ---------- */
  function newGame(d: Diff = diff) {
    diff = d;
    const spec = DIFFS[d];
    // Lay long boards along the screen's long axis.
    const portrait = stage.clientHeight > stage.clientWidth * 1.15;
    let [w, h] = portrait ? [spec.short, spec.long] : [spec.long, spec.short];
    let mines = spec.mines;
    if (d === "hard") [w, h, mines] = shapeToFit(w, h, mines);
    game?.free();
    const [hi, lo] = randomSeed();
    game = new Minesweeper(w, h, mines, hi, lo, true);
    build();
    persist();
  }

  /** On small screens, trade the usual shape for one with bigger squares, about as many of them, and as many mines for its size. */
  function shapeToFit(w: number, h: number, mines: number): [number, number, number] {
    const W = stage.clientWidth, H = stage.clientHeight;
    const area = w * h;
    let best: [number, number] = [w, h];
    let size = cellFor(w, h, W, H);
    if (size >= RESHAPE_BELOW) return [w, h, mines];
    for (let cols = 12; cols <= 40; cols++) {
      const rows = Math.round(area / cols);
      const next = cellFor(cols, rows, W, H);
      // Between equals, keep closest to the usual shape.
      if (next > size || (next === size && Math.abs(cols - w) < Math.abs(best[0] - w))) {
        best = [cols, rows];
        size = next;
      }
    }
    return [...best, Math.round((mines * best[0] * best[1]) / area)];
  }

  function build() {
    const n = game.width * game.height;
    boardEl.style.setProperty("--cols", String(game.width));
    boardEl.classList.remove("won", "shake");
    minesShown = false;
    boardEl.setAttribute("aria-rowcount", String(game.height));
    boardEl.setAttribute("aria-colcount", String(game.width));
    cells = Array.from({ length: n }, (_, i) => {
      const c = document.createElement("div");
      c.className = "cell h";
      c.dataset.i = String(i);
      c.setAttribute("role", "gridcell");
      return c;
    });
    boardEl.replaceChildren(...cells);
    shown = new Uint8Array(n).fill(HIDDEN);
    cursor = -1;
    statusOut.textContent = "";
    root.querySelectorAll<HTMLButtonElement>("[data-diff]").forEach((b) =>
      b.setAttribute("aria-pressed", String(b.dataset.diff === diff)),
    );
    fit();
    paint();
  }

  function fit() {
    if (!game) return;
    const cell = cellFor(game.width, game.height, stage.clientWidth, stage.clientHeight);
    boardEl.style.setProperty("--cell", `${cell}px`);
    boardEl.style.setProperty("--gap", `${gapFor(cell)}px`);
    boardEl.classList.toggle("flat", phone.matches);
  }

  /* ---------- Rendering ---------- */
  const dist = (a: number, b: number) => {
    const w = game.width;
    return Math.hypot((a % w) - (b % w), Math.floor(a / w) - Math.floor(b / w));
  };

  function paintCell(i: number, code: number) {
    const c = cells[i];
    let cls = "cell ";
    let html = "";
    let label = "";
    if (code <= 8) {
      cls += code ? `o n n${code}` : "o";
      html = code ? String(code) : "";
      label = code ? `${code}` : "empty";
    } else if (code === HIDDEN) {
      cls += "h";
      label = "hidden";
    } else if (code === FLAG) {
      cls += "f";
      html = icons.flag;
      label = "flagged";
    } else if (code === MINE) {
      cls += "m";
      html = icons.mine;
      label = "mine";
    } else if (code === EXPLODED) {
      cls += "x";
      html = icons.mine;
      label = "exploded mine";
    } else if (code === WRONG) {
      cls += "w";
      html = icons.flag;
      label = "wrong flag";
    }
    if (i === cursor) cls += " cursor";
    c.className = cls;
    c.innerHTML = html;
    c.setAttribute("aria-label", label);
  }

  /** Update changed cells. `origin` animates opened squares rippling out. */
  function paint(origin = -1) {
    const board = game.board();
    for (let i = 0; i < board.length; i++) {
      const code = board[i];
      if (code === shown[i]) continue;
      paintCell(i, code);
      const c = cells[i];
      if (origin >= 0 && (code <= 8 || code === MINE)) {
        const step = code === MINE ? 40 : 22;
        c.style.setProperty("--d", `${Math.min(700, Math.round(dist(i, origin) * step))}ms`);
        if (code <= 8) c.classList.add("pop");
      } else {
        c.style.removeProperty("--d");
      }
    }
    shown = board;
    minesOut.textContent = String(game.mines - game.flags);
    undoBtn.disabled = !game.canUndo;
    hintBtn.disabled = game.status !== PLAYING;
    // There's nothing to hint at after a mine, so its place goes to showing the rest.
    const lost = game.status === LOST;
    hintBtn.hidden = lost;
    minesBtn.hidden = !lost;
    minesBtn.disabled = minesShown;
    boardEl.classList.toggle("lost", lost);
  }

  function setCursor(i: number) {
    if (cursor >= 0) cells[cursor]?.classList.remove("cursor");
    cursor = i;
    if (cursor >= 0) cells[cursor].classList.add("cursor");
  }

  /* ---------- Moves ---------- */
  function clearHint() {
    clearTimeout(hintTimer);
    boardEl.querySelectorAll(".hint").forEach((e) => e.classList.remove("hint"));
  }

  function after(origin: number) {
    clearHint();
    const status = game.status;
    const before = shown;
    paint(origin);
    const opened = shown.filter((code, i) => code <= 8 && before[i] > 8).length;
    play(status === LOST ? "mine" : opened >= SWEEP ? "sweep" : "open");
    if (status === LOST) {
      boardEl.classList.remove("shake");
      void boardEl.offsetWidth;
      boardEl.classList.add("shake");
      navigator.vibrate?.(60);
      statusOut.textContent = "Mine hit";
    } else if (status === WON) {
      // Wave the flags outward from the last square opened.
      game.board().forEach((code, i) => {
        if (code === FLAG) cells[i].style.setProperty("--d", `${Math.round(dist(i, origin) * 35)}ms`);
      });
      boardEl.classList.add("won");
      play("win");
      statusOut.textContent = "Cleared";
    }
    persist();
  }

  function primary(i: number) {
    const code = game.board()[i];
    if (game.status === WON || game.status === LOST) return;
    if (code <= 8) {
      if (game.chord(i).length) after(i);
    } else if (flagMode && game.status !== READY) {
      secondary(i);
    } else if (code === HIDDEN) {
      game.reveal(i);
      after(i);
    }
  }

  function secondary(i: number) {
    const code = game.board()[i];
    if (code <= 8) return primary(i);
    if (game.status === READY) return deny(i);
    if (game.toggleFlag(i)) {
      navigator.vibrate?.(8);
      play(game.board()[i] === FLAG ? "place" : "erase");
      paint();
      persist();
    }
  }

  function undo() {
    if (!game.undo()) return;
    minesShown = false;
    statusOut.textContent = "";
    boardEl.classList.remove("shake");
    play("undo");
    paint();
    persist();
  }

  function showMines() {
    if (minesShown || !game.showMines()) return;
    minesShown = true;
    paint(shown.indexOf(EXPLODED));
    statusOut.textContent = "Mines shown";
    persist();
  }

  function hint() {
    const i = game.hint();
    if (i < 0) return;
    clearHint();
    cells[i].classList.add("hint");
    hintTimer = window.setTimeout(clearHint, 2400);
  }

  function toggleFlagMode(on = !flagMode) {
    flagMode = on;
    flagBtn.classList.toggle("on", on);
    flagBtn.setAttribute("aria-pressed", String(on));
  }

  function deny(i: number) {
    const c = cells[i];
    c.classList.remove("deny");
    void c.offsetWidth;
    c.classList.add("deny");
    c.addEventListener("animationend", () => c.classList.remove("deny"), { once: true });
  }

  /* ---------- Input ---------- */
  let press: { i: number; id: number; x: number; y: number; timer?: number; fired: boolean } | null = null;
  const cellAt = (e: Event) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>(".cell");
    return el ? Number(el.dataset.i) : -1;
  };
  const endPress = () => {
    if (!press) return;
    clearTimeout(press.timer);
    cells[press.i]?.classList.remove("press");
    press = null;
  };

  boardEl.addEventListener("pointerdown", (e) => {
    const i = cellAt(e);
    if (i < 0) return;
    if (e.button === 2) {
      secondary(i);
      return;
    }
    if (e.button !== 0) return;
    endPress();
    press = { i, id: e.pointerId, x: e.clientX, y: e.clientY, fired: false };
    const code = game.board()[i];
    if ((code === HIDDEN || code === FLAG) && game.status !== LOST) cells[i].classList.add("press");
    if (e.pointerType !== "mouse") {
      press.timer = window.setTimeout(() => {
        if (!press) return;
        press.fired = true;
        cells[press.i].classList.remove("press");
        secondary(press.i);
      }, LONG_PRESS_MS);
    }
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (press && e.pointerId === press.id && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 10) endPress();
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (!press || e.pointerId !== press.id) return;
    const { i, fired } = press;
    endPress();
    if (!fired && cellAt(e) === i) primary(i);
  });
  boardEl.addEventListener("pointercancel", endPress);
  boardEl.addEventListener("pointerleave", endPress);

  boardEl.addEventListener("keydown", (e) => {
    const w = game.width, h = game.height;
    const move = (dx: number, dy: number) => {
      const c = cursor < 0 ? 0 : cursor;
      const x = Math.min(w - 1, Math.max(0, (c % w) + dx));
      const y = Math.min(h - 1, Math.max(0, Math.floor(c / w) + dy));
      setCursor(y * w + x);
    };
    const k = e.key;
    if (k === "ArrowLeft") move(-1, 0);
    else if (k === "ArrowRight") move(1, 0);
    else if (k === "ArrowUp") move(0, -1);
    else if (k === "ArrowDown") move(0, 1);
    else if ((k === " " || k === "Enter") && cursor >= 0) primary(cursor);
    else if ((k === "f" || k === "F") && cursor >= 0) secondary(cursor);
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
  boardEl.addEventListener("focus", (e) => {
    // Not when it only gets focus back from the sheet the theme ball opens.
    if ((e.relatedTarget as Element | null)?.closest("dialog")) return;
    if (cursor < 0 && boardEl.matches(":focus-visible")) setCursor(0);
  });

  const onKey = (e: KeyboardEvent) => {
    if (e.altKey) return;
    const k = e.key.toLowerCase();
    if ((e.metaKey || e.ctrlKey) && k === "z") undo();
    else if (e.metaKey || e.ctrlKey) return;
    else if (k === "u") undo();
    else if (k === "h") hint();
    else if (k === "m") showMines();
    else if (k === "n") newGame();
    else if (k === "f") toggleFlagMode();
    else return;
    e.preventDefault();
  };
  document.addEventListener("keydown", onKey);

  // On the screen, not `root`, which outlives it.
  $(".game").addEventListener("click", (e) => {
    const t = (e.target as HTMLElement).closest<HTMLElement>("[data-act], [data-diff]");
    if (!t) return;
    if (t.dataset.diff) return newGame(t.dataset.diff as Diff);
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "undo": undo(); break;
      case "hint": hint(); break;
      case "mines": showMines(); break;
      case "flag": toggleFlagMode(); break;
      case "new": newGame(); break;
    }
  });

  const ro = new ResizeObserver(fit);
  ro.observe(stage);
  const onHide = () => document.visibilityState === "hidden" && persist();
  document.addEventListener("visibilitychange", onHide);
  window.addEventListener("pagehide", persist);

  /* ---------- Start ---------- */
  if (restore() && game.status !== WON && game.status !== LOST) {
    build();
  } else {
    newGame(diff);
  }

  return () => {
    persist();
    clearHint();
    ro.disconnect();
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("visibilitychange", onHide);
    window.removeEventListener("pagehide", persist);
    game.free();
  };
}
