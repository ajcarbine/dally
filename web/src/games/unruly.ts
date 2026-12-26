import "./unruly.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, ripple, store } from "../ui";
import { randomSeed, Unruly } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

type Count = 2 | 3;
/** How light each is, in the order of the Rust core's codes, from 1. */
const COLORS: Record<Count, string[]> = { 2: ["light", "dark"], 3: ["light", "dark", "medium"] };
/** Short side first. Long boards turn sideways where the screen is wide. */
const SIZES: Record<Count, [number, number][]> = {
  2: [[8, 8], [10, 10], [10, 14]],
  3: [[6, 6], [9, 9], [9, 12]],
};
const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const WIDE = "(min-width: 760px), (orientation: landscape) and (max-height: 520px)"; // as in unruly.css

const SAVE_KEY = "dally.unruly";
/** There used to be a puzzle in play for each number of colors. This is the one set aside. */
const OTHER_KEY = "dally.unruly.other";
const OPTIONS_KEY = "dally.unruly.options";
const LONG_PRESS_MS = 340;
/** Taps on one square closer together than this are one move. */
const TAPS_MS = 1000;

const OPTIONS = {
  clashes: { label: "Mark broken rules", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};
/** For the next puzzle, so it's with the size and level. */
const UNIQUE = { unique: { label: "No matching lines", on: false } };

const KEYS = [
  ["Arrows", "Move"],
  ["Space / Shift+Space", "Next / previous color"],
  ["1 / 2 / 3", "Color"],
  ["Backspace", "Clear"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
];

// Reasons from the Rust core.
const NEIGHBORS = 0, FULL = 1, NEEDED = 2, TWIN = 3, LINE = 4;

interface Hint {
  cell: number;
  color: number;
  reason: number;
  /** The line it comes from, rows first, or -1 if it isn't just one. */
  line: number;
  /** Filled squares it follows from. */
  support: Set<number>;
  /** First press says where to look; the second explains. */
  explained: boolean;
}

/** From when each number of colors had its own: the last one played stays in play. */
function adoptOldSaves() {
  try {
    const last = localStorage.getItem("dally.unruly.last") === "3" ? 3 : 2;
    const current = localStorage.getItem(`dally.unruly.${last}`);
    const other = localStorage.getItem(`dally.unruly.${5 - last}`);
    // If there's no room, this stops before anything is removed.
    if (other) localStorage.setItem(OTHER_KEY, other);
    if (current) localStorage.setItem(SAVE_KEY, current);
    for (const old of ["2", "3", "last"]) localStorage.removeItem(`dally.unruly.${old}`);
  } catch {
    // Blocked or full storage: there's nothing to move, or nowhere to move it.
  }
}

export function mountUnruly(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;
  const counts: Record<Count, string> = { 2: "Two colors", 3: "Three colors" };

  root.innerHTML = `
    <main class="screen game unruly">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Unruly</h1>
        <button class="btn un-kind" data-act="kind" aria-haspopup="dialog" title="Colors, size, and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="un-play">
        <div class="un-stage">
          <div class="un-board" role="grid" tabindex="0"></div>
        </div>
        <div class="un-panel">
          ${messageHtml}
          <div class="un-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("check", icons.check, "Check", "C")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(
        OPTIONS,
        `<button class="btn" data-act="restart">Start over</button>
         <ul class="un-legend">
           <li><i class="un un-dark un-given"><i class="un-tile"></i></i> Given</li>
           <li><i class="un un-dark"><i class="un-tile"></i></i> Yours</li>
           <li><b>Hold or right-click</b> Previous color</li>
           <li><b>Drag</b> Copy color</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options un-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="segmented un-colors" role="group" aria-label="Colors">
            ${([2, 3] as Count[])
              .map((n) => `<button data-colors="${n}" title="${counts[n]}" aria-label="${counts[n]}">${COLORS[n].map((c) => `<i class="un-${c}"></i>`).join("")}</button>`)
              .join("")}
          </div>
          <div class="segmented" role="group" aria-label="Size">${[0, 1, 2].map((k) => `<button data-size="${k}"></button>`).join("")}</div>
          <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
          <label><span>${UNIQUE.unique.label}</span><input type="checkbox" role="switch" data-option="unique" /></label>
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".unruly");
  const playEl = $(".un-play");
  const boardEl = $(".un-board");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.un-new)");
  const newDialog = $<HTMLDialogElement>(".un-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, checkBtn, newBtn] = ["undo", "redo", "hint", "check", "new"].map(button);
  const kindBtn = button("kind");
  const wide = matchMedia(WIDE);

  const options = loadOptions(OPTIONS_KEY, { ...OPTIONS, ...UNIQUE });
  let game!: Unruly;
  let count: Count = 2;
  let w = 0, h = 0;
  let givens: Uint8Array = new Uint8Array();
  let cursor = 0; // where the arrow keys are
  let keys = false; // show the cursor only while the keyboard is in use
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /** What a color code is called. The same names are the classes that paint it. */
  const name = (color: number) => COLORS[count][color - 1];
  /** Width and height, for this screen. */
  const shape = (colors: Count, k: number) => (wide.matches ? [...SIZES[colors][k]].reverse() : SIZES[colors][k]);
  const colorsOf = (g: Unruly) => g.colors as Count;
  const sizeOf = (g: Unruly) => Math.max(0, SIZES[colorsOf(g)].findIndex(([a, b]) => a * b === g.width * g.height));
  /** Worth going back to. */
  const underway = (g: Unruly) => g.canUndo && !g.solved;

  const lineName = (line: number) => (line < h ? "row" : "column");
  const LineName = (line: number) => (line < h ? "Row" : "Column");
  const inLine = (i: number, line: number) => (line < h ? Math.floor(i / w) === line : i % w === line - h);

  /** What to look for. The board shows where. */
  function nudge({ reason, line }: Hint): string {
    if (reason === NEIGHBORS) return "Neighbors";
    if (reason === TWIN) return `Similar ${lineName(line)}s`;
    if (reason === FULL || reason === NEEDED) return line < 0 ? "Counts and neighbors" : `${LineName(line)} count`;
    return reason === LINE ? "One of a color left" : "Two of a color left";
  }

  function explain({ reason, line }: Hint): string {
    if (reason === NEIGHBORS) return count === 2 ? "Otherwise three together" : "Touches both other colors";
    if (reason === FULL) return line < 0 ? "Other colors used up or adjacent" : `Only color left in the ${lineName(line)}`;
    if (reason === NEEDED) return `${LineName(line)} needs it everywhere it fits`;
    if (reason === TWIN) return `Otherwise matches another ${lineName(line)}`;
    return `Otherwise the ${lineName(line)} can't be finished`;
  }

  /* ---------- Board ---------- */
  let cells: HTMLElement[] = [];

  function build() {
    cells = Array.from({ length: w * h }, (_, i) => {
      const c = document.createElement("div");
      c.id = `un${i}`;
      c.setAttribute("role", "gridcell");
      c.innerHTML = `<i class="un-tile"></i>`;
      return c;
    });
    boardEl.setAttribute("aria-label", `Unruly board, ${counts[count].toLowerCase()}`);
    playEl.style.setProperty("--w", String(w));
    playEl.style.setProperty("--h", String(h));
    boardEl.replaceChildren(
      ...Array.from({ length: h }, (_, r) => {
        const row = document.createElement("div");
        row.setAttribute("role", "row");
        row.append(...cells.slice(r * w, (r + 1) * w));
        return row;
      }),
    );
  }

  function paint() {
    const board = game.board();
    // Squares a drag has passed over show what letting go would do.
    if (drag?.moved) for (const i of drag.over) board[i] = drag.color;
    const solved = game.solved;
    // Check's answer stands alone: a square that breaks a rule isn't always the wrong one.
    const clashes = new Set(options.clashes && !drag?.moved && !wrong.size ? game.clashes() : []);
    const explained = hint?.explained ? hint : null;

    cells.forEach((c, i) => {
      const color = i === explained?.cell ? explained.color : board[i];
      let cls = "un";
      if (color) cls += ` un-${name(color)}`;
      if (givens[i]) cls += " un-given";
      if (wrong.has(i)) cls += " wrong";
      if (clashes.has(i)) cls += " clash";
      if (i === hint?.cell) cls += " key";
      else if (hint && (hint.explained ? !hint.support.has(i) : hint.line >= 0 && !inLine(i, hint.line))) cls += " dim";
      if (keys && !solved && i === cursor) cls += " cursor";
      // Left alone if it's the same, so nothing on it starts again.
      if (c.className !== cls) c.className = cls;

      const says = [`Row ${Math.floor(i / w) + 1}, column ${(i % w) + 1}`, board[i] ? name(board[i]) : "empty"];
      if (givens[i]) says.push("given");
      if (clashes.has(i)) says.push("breaks a rule");
      if (wrong.has(i)) says.push("wrong");
      c.setAttribute("aria-label", says.join(", "));
    });

    boardEl.classList.toggle("solved", solved);
    boardEl.setAttribute("aria-activedescendant", `un${cursor}`);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = solved;
    newBtn.classList.toggle("primary", solved);
    kindBtn.innerHTML = `<span>${w}×${h} ${LEVELS[game.level]}</span>${icons.back}`;
    screen.classList.toggle("left", options.left);
  }

  /** Drop whatever was being pointed out. */
  function quiet() {
    hint = null;
    wrong = new Set();
    say("");
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));
  /** Plays a move's sound, once it's been made. */
  const sounds = moveSounds(() => game.clashes(), () => options.clashes);

  function load(key: string): Unruly | undefined {
    try {
      return Unruly.load(fromB64(localStorage.getItem(key) ?? ""));
    } catch {
      return undefined;
    }
  }

  function create(colors: Count, k: number, level: number): Unruly {
    const [x, y] = shape(colors, k);
    return new Unruly(x, y, colors, level, colors === 2 && options.unique, ...randomSeed());
  }

  function open(next: Unruly) {
    endDrag();
    game?.free();
    game = next;
    count = colorsOf(game);
    w = game.width;
    h = game.height;
    givens = game.givens();
    cursor = 0;
    lastTap = null;
    quiet();
    build();
    paint();
    persist();
    sounds();
  }

  function newGame(colors = count, k = sizeOf(game), level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = underway(game) ? game.save() : null;
    open(create(colors, k, level));
    if (previous) {
      announce("New puzzle");
      say("", {
        label: "Restore last puzzle",
        run: () => {
          const old = Unruly.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /** The puzzle set aside, if it's worth going back to. */
  function loadOther(): Unruly | undefined {
    const other = load(OTHER_KEY);
    if (other && underway(other)) return other;
    other?.free();
  }

  /** Trade places with the puzzle set aside, so neither is lost. */
  function swap() {
    const other = loadOther();
    if (!other) return;
    const current = underway(game) ? toB64(game.save()) : "";
    open(other);
    store(OTHER_KEY, current);
    offerOther();
  }

  function offerOther() {
    const other = loadOther();
    if (!other) return;
    say("", { label: `Restore ${colorsOf(other) === 2 ? "two" : "three"}-color puzzle`, run: swap });
    other.free();
  }

  /* ---------- New puzzle ---------- */
  let pick: { colors: Count; size: number; level: number } = { colors: 2, size: 0, level: 0 };

  function paintPick() {
    const mark = (b: HTMLElement, on: boolean) => b.setAttribute("aria-pressed", String(on));
    root.querySelectorAll<HTMLElement>("[data-colors]").forEach((b) => mark(b, Number(b.dataset.colors) === pick.colors));
    root.querySelectorAll<HTMLElement>("[data-size]").forEach((b, k) => {
      b.textContent = shape(pick.colors, k).join("×");
      mark(b, k === pick.size);
    });
    root.querySelectorAll<HTMLElement>("[data-level]").forEach((b, k) => mark(b, k === pick.level));
    // With three colors, matching lines never come into it.
    newDialog.querySelector("label")!.hidden = pick.colors === 3;
  }

  function choose() {
    pick = { colors: count, size: sizeOf(game), level: game.level };
    paintPick();
    newDialog.showModal();
  }

  /* ---------- Moves ---------- */
  /** `at` is the square that changed, or one of them. */
  function changed(at: number, sound: Sound) {
    quiet();
    if (game.solved) {
      ripple(cells, w, at);
      say("Solved!");
      play("win");
    }
    paint();
    persist();
    sounds(sound);
  }

  let lastTap: { cell: number; at: number } | null = null;

  function put(i: number, color: number) {
    if (game.solved) return;
    if (givens[i]) return announce("Given");
    // Getting to a later color takes a few taps, but only one undo.
    const now = performance.now();
    const again = lastTap?.cell === i && now - lastTap.at < TAPS_MS;
    const before = game.board()[i];
    // Back where it started, there's no move left for the next tap to be part of.
    const moved = again ? game.refill([i], color) : game.fill([i], color);
    if (before === color) return;
    lastTap = moved ? { cell: i, at: now } : null;
    changed(i, color ? "place" : "erase");
    if (keys) announce(color ? name(color) : "Empty");
  }

  /** Through the colors and back to empty, either way around. */
  const cycle = (i: number, by: 1 | -1) => put(i, (game.board()[i] + by + count + 1) % (count + 1));

  function step(move: () => Uint32Array) {
    lastTap = null;
    const touched = move();
    if (touched.length) changed(touched[0], "undo");
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  /* ---------- Help ---------- */
  function check() {
    if (game.solved) return;
    quiet();
    wrong = new Set(game.mistakes());
    if (!wrong.size) {
      say("No mistakes");
    } else {
      say(wrong.size === 1 ? "1 wrong square" : `${wrong.size} wrong squares`, {
        label: "Clear",
        run: () => {
          lastTap = null;
          game.clearMistakes();
          changed(0, "erase");
        },
      });
    }
    paint();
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
    if (game.solved) return;
    if (hint?.explained) {
      lastTap = null;
      return put(hint.cell, hint.color);
    }
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: "Fill", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    const found = game.hint();
    if (!found) {
      // Nothing sound follows from a wrong square, so that comes first.
      say("Wrong square on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [cell, color, reason, line, ...support] = found;
    hint = { cell, color, reason, line: line - 1, support: new Set(support), explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  // A press that stays on its square steps through the colors. One that leaves it copies
  // that square's color to the empty ones it passes over. From an empty square, it clears.
  // It never paints over another color, so a drag that strays does no harm.
  let drag: { id: number; from: number; color: number; over: Set<number>; x: number; y: number; moved: boolean; held: boolean } | null = null;
  let hold: number | undefined;

  function cellAt(clientX: number, clientY: number) {
    const r = boardEl.getBoundingClientRect();
    const x = Math.floor(((clientX - r.left) / r.width) * w);
    const y = Math.floor(((clientY - r.top) / r.height) * h);
    return x >= 0 && x < w && y >= 0 && y < h ? y * w + x : -1;
  }

  function endDrag() {
    clearTimeout(hold);
    drag = null;
  }

  function dragTo(x: number, y: number) {
    if (!drag) return;
    const board = game.board();
    const pass = (i: number) => {
      if (i >= 0 && !givens[i] && (board[i] === 0) !== (drag!.color === 0)) drag!.over.add(i);
    };
    // A quick drag skips squares, so look along the way too.
    const steps = Math.ceil(Math.hypot(x - drag.x, y - drag.y) / 8);
    for (let k = 1; k <= steps; k++) pass(cellAt(drag.x + ((x - drag.x) * k) / steps, drag.y + ((y - drag.y) * k) / steps));
    drag.x = x;
    drag.y = y;
  }

  boardEl.addEventListener("pointerdown", (e) => {
    const i = cellAt(e.clientX, e.clientY);
    if (drag || i < 0 || (e.button !== 0 && e.button !== 2) || !e.isPrimary || game.solved) return;
    boardEl.setPointerCapture(e.pointerId);
    keys = false;
    drag = { id: e.pointerId, from: i, color: game.board()[i], over: new Set(), x: e.clientX, y: e.clientY, moved: false, held: false };
    const back = () => {
      if (!drag) return;
      drag.held = true;
      cycle(i, -1);
    };
    if (e.button === 2) back();
    else {
      hold = window.setTimeout(() => {
        back();
        navigator.vibrate?.(8);
      }, LONG_PRESS_MS);
    }
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (keys) {
      keys = false;
      paint();
    }
    if (!drag || e.pointerId !== drag.id || drag.held) return;
    if (!drag.moved) {
      if (cellAt(e.clientX, e.clientY) === drag.from) return;
      drag.moved = true;
      clearTimeout(hold);
      if (hint || wrong.size) quiet();
    }
    dragTo(e.clientX, e.clientY);
    paint();
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { from, color, over, moved, held } = drag;
    endDrag();
    if (held) return;
    if (!moved) return cycle(from, 1);
    lastTap = null;
    if (over.size && game.fill(Uint32Array.from(over), color)) changed([...over].pop()!, color ? "place" : "erase");
    else paint();
  });
  boardEl.addEventListener("pointercancel", () => {
    endDrag();
    paint();
  });
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".un-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-size], [data-level], [data-colors]");
    if (!t) return;
    if (t.dataset.size) pick.size = Number(t.dataset.size);
    if (t.dataset.level) pick.level = Number(t.dataset.level);
    if (t.dataset.colors) pick.colors = Number(t.dataset.colors) as Count;
    if (t.dataset.size || t.dataset.level || t.dataset.colors) return paintPick();
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "kind": choose(); break;
      case "start":
        newDialog.close();
        newGame(pick.colors, pick.size, pick.level);
        break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": nextHint(); break;
      case "check": check(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        lastTap = null;
        if (game.restart()) changed(0, "undo");
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, paint);
  bindOptions(newDialog, OPTIONS_KEY, options, paintPick);
  wide.addEventListener("change", paintPick); // the sizes turn with the screen

  /* ---------- Keyboard ---------- */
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
      // The first press only shows where the cursor is.
      if (keys) {
        const x = ((cursor % w) + move[0] + w) % w;
        const y = (Math.floor(cursor / w) + move[1] + h) % h;
        cursor = y * w + x;
      }
      keys = true;
      paint();
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    const color = Number(k);
    if (k !== " " && color >= 1 && color <= count) {
      keys = true;
      put(cursor, color);
      return e.preventDefault();
    }
    switch (k) {
      case " ":
      case "Enter":
        keys = true;
        cycle(cursor, e.shiftKey ? -1 : 1);
        break;
      case "Backspace":
      case "Delete":
      case "0":
        keys = true;
        put(cursor, 0);
        break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "c": check(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        quiet();
        paint();
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  adoptOldSaves();
  const saved = load(SAVE_KEY);
  if (saved && !saved.solved) {
    open(saved);
    offerOther();
  } else {
    const other = loadOther();
    open(other ?? (saved ? create(colorsOf(saved), sizeOf(saved), saved.level) : create(2, 0, 0)));
    if (other) store(OTHER_KEY, "");
  }

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    wide.removeEventListener("change", paintPick);
    game.free();
  };
}
