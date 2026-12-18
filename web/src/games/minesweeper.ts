import { icons } from "../icons";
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
const BEST_KEY = "dally.minesweeper.best";
const LONG_PRESS_MS = 340;

interface Saved {
  diff: Diff;
  data: string;
  elapsed: number;
  hints: number;
  rescues: number;
}

const toB64 = (u: Uint8Array) => btoa(String.fromCharCode(...u));
const fromB64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

function fmt(ms: number, tenths = false) {
  const s = ms / 1000;
  const m = Math.floor(s / 60);
  const sec = tenths ? (s % 60).toFixed(1).padStart(4, "0") : String(Math.floor(s % 60)).padStart(2, "0");
  return `${m}:${sec}`;
}

function loadBest(): Partial<Record<Diff, number>> {
  try {
    return JSON.parse(localStorage.getItem(BEST_KEY) ?? "{}");
  } catch {
    return {};
  }
}

export function mountMinesweeper(root: HTMLElement): () => void {
  root.innerHTML = `
    <main class="screen game">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Minesweeper</h1>
        <div class="segmented" role="group" aria-label="Difficulty">
          ${Object.entries(DIFFS).map(([k, d]) => `<button data-diff="${k}">${d.label}</button>`).join("")}
        </div>
      </div>
      <div class="statusbar">
        <span class="chip mines" title="Mines left">${icons.mineChip}<span data-out="mines">0</span></span>
        <span class="chip time" title="Time">${icons.clock}<span data-out="time">0:00</span></span>
      </div>
      <div class="stage">
        <div class="board" role="grid" tabindex="0" aria-label="Minefield"></div>
      </div>
      <div class="toolbar">
        <button class="btn" data-act="undo" title="Undo (U)">${icons.undo}<span class="label">Undo</span></button>
        <button class="btn" data-act="hint" title="Hint (H)">${icons.hint}<span class="label">Hint</span></button>
        <button class="btn" data-act="flag" title="Flag mode (F)" aria-pressed="false">${icons.flagOutline}<span class="label">Flag mode</span></button>
        <button class="btn primary" data-act="new" title="New game (N)">${icons.refresh}<span class="label">New game</span></button>
      </div>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const stage = $(".stage");
  const boardEl = $(".board");
  const minesOut = $('[data-out="mines"]');
  const timeOut = $('[data-out="time"]');
  const undoBtn = $<HTMLButtonElement>('[data-act="undo"]');
  const hintBtn = $<HTMLButtonElement>('[data-act="hint"]');
  const flagBtn = $<HTMLButtonElement>('[data-act="flag"]');

  let diff: Diff = "easy";
  let game!: Minesweeper;
  let shown: Uint8Array = new Uint8Array(0); // board codes currently in the DOM
  let cells: HTMLDivElement[] = [];
  let flagMode = false;
  let cursor = -1;
  let hints = 0;
  let rescues = 0; // undos after hitting a mine
  let elapsed = 0;
  let startedAt: number | null = null;
  let tick: number | undefined;
  let hintTimer: number | undefined;

  /* ---------- Timer ---------- */
  const now = () => elapsed + (startedAt === null ? 0 : performance.now() - startedAt);
  const showTime = () => (timeOut.textContent = fmt(now()));
  function startClock() {
    if (startedAt !== null) return;
    startedAt = performance.now();
    tick = window.setInterval(showTime, 250);
  }
  function stopClock() {
    if (startedAt === null) return;
    elapsed = now();
    startedAt = null;
    clearInterval(tick);
    showTime();
  }

  /* ---------- Persistence ---------- */
  function persist() {
    const saved: Saved = { diff, data: toB64(game.save()), elapsed: now(), hints, rescues };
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
      elapsed = saved.elapsed;
      hints = saved.hints;
      rescues = saved.rescues;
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
    const [w, h] = portrait ? [spec.short, spec.long] : [spec.long, spec.short];
    game?.free();
    const [hi, lo] = randomSeed();
    game = new Minesweeper(w, h, spec.mines, hi, lo, true);
    stopClock();
    elapsed = 0;
    hints = 0;
    rescues = 0;
    showTime();
    build();
    persist();
  }

  function build() {
    const n = game.width * game.height;
    boardEl.style.setProperty("--cols", String(game.width));
    boardEl.classList.remove("won", "shake");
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
    root.querySelector(".result")?.remove();
    root.querySelectorAll<HTMLButtonElement>("[data-diff]").forEach((b) =>
      b.setAttribute("aria-pressed", String(b.dataset.diff === diff)),
    );
    fit();
    paint();
  }

  function fit() {
    if (!game) return;
    const W = stage.clientWidth, H = stage.clientHeight;
    // Each cell costs ~1.08 cells with its gap; padding adds ~0.5 cell.
    const size = Math.min(W / (game.width * 1.08 + 0.5), H / (game.height * 1.08 + 0.5));
    boardEl.style.setProperty("--cell", `${Math.max(12, Math.min(48, Math.floor(size)))}px`);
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
    showTime();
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
    if (status === PLAYING) startClock();
    if (status === WON || status === LOST) stopClock();
    paint(origin);
    if (status === LOST) {
      boardEl.classList.remove("shake");
      void boardEl.offsetWidth;
      boardEl.classList.add("shake");
      navigator.vibrate?.(60);
      showResult();
    } else if (status === WON) {
      // Wave the flags outward from the last square opened.
      game.board().forEach((code, i) => {
        if (code === FLAG) cells[i].style.setProperty("--d", `${Math.round(dist(i, origin) * 35)}ms`);
      });
      boardEl.classList.add("won");
      showResult();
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
    if (game.status === READY) return toast("Tap anywhere to start — the first square is always safe.");
    if (game.toggleFlag(i)) {
      navigator.vibrate?.(8);
      paint();
      persist();
    }
  }

  function undo() {
    const wasLost = game.status === LOST;
    if (!game.undo()) return;
    if (wasLost) rescues++;
    root.querySelector(".result")?.remove();
    boardEl.classList.remove("shake");
    if (game.status === PLAYING) startClock();
    else stopClock();
    paint();
    persist();
  }

  function hint() {
    const i = game.hint();
    if (i < 0) return;
    hints++;
    clearHint();
    cells[i].classList.add("hint");
    hintTimer = window.setTimeout(clearHint, 2400);
    persist();
  }

  function toggleFlagMode(on = !flagMode) {
    flagMode = on;
    flagBtn.classList.toggle("on", on);
    flagBtn.setAttribute("aria-pressed", String(on));
  }

  /* ---------- Result card & toast ---------- */
  function showResult() {
    root.querySelector(".result")?.remove();
    const card = document.createElement("div");
    card.className = "result";
    if (game.status === WON) {
      const t = now();
      const assisted = hints > 0 || rescues > 0;
      const best = loadBest();
      const prev = best[diff];
      const isBest = !assisted && (prev === undefined || t < prev);
      if (isBest) {
        best[diff] = t;
        localStorage.setItem(BEST_KEY, JSON.stringify(best));
      }
      card.innerHTML = `
        <h2>Cleared!</h2>
        ${isBest ? `<p class="new-best">New best time</p>` : assisted ? `<p>Assisted — ${[hints && `${hints} hint${hints > 1 ? "s" : ""}`, rescues && `${rescues} undo${rescues > 1 ? "s" : ""}`].filter(Boolean).join(", ")}</p>` : ""}
        <div class="stats">
          <div><b>${fmt(t, true)}</b><span>Time</span></div>
          ${best[diff] !== undefined ? `<div><b>${fmt(best[diff]!, true)}</b><span>Best · ${DIFFS[diff].label}</span></div>` : ""}
        </div>
        <div class="actions"><button class="btn primary" data-act="new">${icons.refresh}Play again</button></div>`;
    } else {
      card.innerHTML = `
        <h2>Boom.</h2>
        <p>Every square on this board could be worked out. Take it back?</p>
        <div class="actions">
          <button class="btn" data-act="undo">${icons.undo}Undo</button>
          <button class="btn primary" data-act="new">${icons.refresh}New game</button>
        </div>`;
    }
    stage.append(card);
  }

  function toast(msg: string) {
    root.querySelector(".toast")?.remove();
    const t = document.createElement("div");
    t.className = "toast";
    t.textContent = msg;
    stage.append(t);
    setTimeout(() => t.remove(), 2200);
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
    if (code === HIDDEN || code === FLAG) cells[i].classList.add("press");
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
  boardEl.addEventListener("focus", () => cursor < 0 && boardEl.matches(":focus-visible") && setCursor(0));

  const onKey = (e: KeyboardEvent) => {
    if (e.altKey) return;
    const k = e.key.toLowerCase();
    if ((e.metaKey || e.ctrlKey) && k === "z") undo();
    else if (e.metaKey || e.ctrlKey) return;
    else if (k === "u") undo();
    else if (k === "h") hint();
    else if (k === "n") newGame();
    else if (k === "f") toggleFlagMode();
    else return;
    e.preventDefault();
  };
  document.addEventListener("keydown", onKey);

  root.addEventListener("click", (e) => {
    const t = (e.target as HTMLElement).closest<HTMLElement>("[data-act], [data-diff]");
    if (!t) return;
    if (t.dataset.diff) return newGame(t.dataset.diff as Diff);
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "undo": undo(); break;
      case "hint": hint(); break;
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
    if (game.status === PLAYING) startClock();
  } else {
    newGame(diff);
  }

  return () => {
    persist();
    stopClock();
    clearHint();
    ro.disconnect();
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("visibilitychange", onHide);
    window.removeEventListener("pagehide", persist);
    game.free();
  };
}
