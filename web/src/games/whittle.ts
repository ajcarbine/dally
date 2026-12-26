import "./whittle.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, ripple, store } from "../ui";
import { randomSeed, Whittle } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

/** By code from the Rust core. `tops` are the highest numbers on the grid. */
const OPS = [
  { name: "Add", sign: "+", low: 1, tops: [9, 19] },
  { name: "Multiply", sign: "×", low: 2, tops: [9, 12] },
];
const MULTIPLY = 1;
const SIZES = [5, 6, 7, 8];
const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core

const SAVE_KEY = "dally.whittle";
const OPTIONS_KEY = "dally.whittle.options";
const LONG_PRESS_MS = 340;
/** Taps on one square closer together than this are one move. */
const TAPS_MS = 1000;

const OPTIONS = {
  sums: { label: "Current totals", on: true },
  done: { label: "Dim totals once reached", on: true },
  clashes: { label: "Mark broken rules", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Space / Shift+Space", "Next / previous mark"],
  ["X / K", "Cross out / keep"],
  ["Backspace", "Clear"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
];

// From the Rust core: a square's mark, and the reasons for a hint.
const OPEN = 0, OUT = 1, KEEP = 2;
const MARKS = ["undecided", "crossed out", "kept"];
const DONE = 0, ONE = 1;

interface Hint {
  /** `OUT` or `KEEP`, for every square in it. */
  mark: number;
  reason: number;
  /** The line it comes from, rows first. */
  line: number;
  squares: Uint32Array;
  /** First press says where to look; the second explains. */
  explained: boolean;
}

export function mountWhittle(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;
  const choices = (name: string, label: string, texts: (string | number)[]) =>
    `<div class="segmented" role="group" aria-label="${label}">${texts.map((t, k) => `<button data-${name}="${k}">${t}</button>`).join("")}</div>`;

  root.innerHTML = `
    <main class="screen game whittle">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Whittle</h1>
        <button class="btn wh-kind" data-act="kind" aria-haspopup="dialog" title="Operation, size, and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="wh-play">
        <div class="wh-stage">
          <div class="wh-frame">
            <div class="wh-sign" aria-hidden="true"><b></b></div>
            <div class="wh-totals wh-above" aria-hidden="true"></div>
            <div class="wh-totals wh-beside" aria-hidden="true"></div>
            <div class="wh-board" role="grid" tabindex="0"></div>
          </div>
        </div>
        <div class="wh-panel">
          ${messageHtml}
          <div class="wh-tools">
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
         <ul class="wh-legend">
           <li><i class="wh out"><b>7</b></i> Crossed out</li>
           <li><i class="wh keep"><b>7</b></i> Kept</li>
           <li><b>Tap</b> Crossed out, kept, undecided</li>
           <li><b>Hold or right-click</b> Kept, crossed out, undecided</li>
           <li><b>Drag</b> Cross out several, or copy a mark</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options wh-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          ${choices("op", "Operation", OPS.map((o) => `<b aria-hidden="true">${o.sign}</b> ${o.name}`))}
          ${choices("size", "Size", SIZES.map((n) => `${n}×${n}`))}
          ${choices("top", "Numbers", ["", ""])}
          ${choices("level", "Level", LEVELS)}
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".whittle");
  const frameEl = $(".wh-frame");
  const boardEl = $(".wh-board");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.wh-new)");
  const newDialog = $<HTMLDialogElement>(".wh-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, checkBtn, newBtn] = ["undo", "redo", "hint", "check", "new"].map(button);
  const kindBtn = button("kind");

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Whittle;
  let times = false; // multiplying, not adding
  let n = 0; // squares to a side
  let numbers: Uint8Array = new Uint8Array();
  /** One for each line: rows, then columns. */
  let totals: Uint32Array = new Uint32Array();
  let cursor = 0; // where the arrow keys are
  let keys = false; // show the cursor only while the keyboard is in use
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /* ---------- Hint wording ---------- */
  const lineName = (line: number) => (line < n ? "row" : "column");
  const inLine = (i: number, line: number) => (line < n ? Math.floor(i / n) === line : i % n === line - n);

  /** What to look for. The board shows where. */
  function nudge({ mark, reason, line }: Hint): string {
    if (reason === DONE) return `The rest of the ${lineName(line)}`;
    if (reason === ONE) return mark === OUT ? (times ? "A number that doesn't fit" : "Too big a number") : `A number the ${lineName(line)} needs`;
    return `Ways to make ${totals[line]}`;
  }

  function explain({ mark, reason, line, squares }: Hint): string {
    const total = totals[line];
    const number = numbers[squares[0]];
    if (reason === DONE) return mark === OUT ? `Kept numbers already make ${total}` : `${total} takes everything left`;
    if (reason === ONE) {
      if (mark === KEEP) return `Without the ${number}, this ${lineName(line)} can't ${times ? "make" : "reach"} ${total}`;
      if (times ? total % number : number > total) return times ? `${total} doesn't divide by ${number}` : `The ${number} is more than ${total}`;
      const marks = game.marks();
      const stays = numbers.filter((_, i) => inLine(i, line) && marks[i] === KEEP);
      const kept = stays.reduce((made, v) => (times ? made * v : made + v), times ? 1 : 0);
      if (times) return `With ${kept} kept, that leaves ${total / kept}, which doesn't divide by ${number}`;
      return `With ${kept} kept, the ${number} goes over ${total}`;
    }
    return mark === OUT ? `No way to make ${total} uses the ${number}` : `Every way to make ${total} uses the ${number}`;
  }

  /* ---------- Board ---------- */
  let cells: HTMLElement[] = [];
  let sides: HTMLElement[] = []; // the totals, one for each line

  /** What a line makes now, short enough to go under its total. */
  const short = (made: number) => (made < 10000 ? String(made) : made < 1e6 ? `${Math.floor(made / 1e3)}K` : `${Math.floor(made / 1e6)}M`);

  function build() {
    cells = Array.from(numbers, (v, i) => {
      const c = document.createElement("div");
      c.id = `wh${i}`;
      c.setAttribute("role", "gridcell");
      c.innerHTML = `<b>${v}</b>`;
      return c;
    });
    sides = Array.from(totals, (t) => {
      const s = document.createElement("div");
      s.innerHTML = `<b>${t}</b><span></span>`;
      return s;
    });
    frameEl.style.setProperty("--n", String(n));
    $(".wh-sign b").textContent = OPS[game.op].sign;
    boardEl.setAttribute("aria-label", `Whittle board, ${times ? "multiplication" : "addition"}`);
    $(".wh-beside").replaceChildren(...sides.slice(0, n));
    $(".wh-above").replaceChildren(...sides.slice(n));
    boardEl.replaceChildren(
      ...Array.from({ length: n }, (_, r) => {
        const row = document.createElement("div");
        row.setAttribute("role", "row");
        row.append(...cells.slice(r * n, (r + 1) * n));
        return row;
      }),
    );
  }

  function paint() {
    const marks = game.marks();
    // Squares a drag has passed over show what letting go would do.
    if (drag?.moved) for (const i of drag.over) marks[i] = drag.mark;
    const solved = game.solved;
    const current = game.current();
    const clashes = new Set(options.clashes ? game.clashes() : []);
    const key = new Set(hint?.explained ? hint.squares : []);

    cells.forEach((c, i) => {
      // A win shows what stays, marked or not.
      const mark = solved && marks[i] !== OUT ? KEEP : marks[i];
      let cls = "wh";
      if (mark) cls += mark === OUT ? " out" : " keep";
      if (wrong.has(i)) cls += " wrong";
      if (key.has(i)) cls += " key";
      else if (hint && !inLine(i, hint.line)) cls += " dim";
      if (keys && !solved && i === cursor) cls += " cursor";
      // Left alone if it's the same, so nothing on it starts again.
      if (c.className !== cls) c.className = cls;

      const [row, column] = [Math.floor(i / n), i % n];
      const says = [`Row ${row + 1}, column ${column + 1}`, numbers[i], MARKS[marks[i]]];
      if (wrong.has(i)) says.push("wrong");
      says.push(`row ${current[row]} of ${totals[row]}`, `column ${current[n + column]} of ${totals[n + column]}`);
      c.setAttribute("aria-label", says.join(", "));
    });

    sides.forEach((s, l) => {
      const reached = current[l] === totals[l];
      let cls = "wh-total";
      if (clashes.has(l)) cls += " clash";
      else if (reached && options.done) cls += " done";
      if (hint?.line === l) cls += " key";
      else if (hint) cls += " dim";
      s.className = cls;
      // Once they match, one number says it all.
      s.lastElementChild!.textContent = options.sums && !reached ? short(current[l]) : "";
    });

    frameEl.classList.toggle("solved", solved);
    boardEl.setAttribute("aria-activedescendant", `wh${cursor}`);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = solved;
    newBtn.classList.toggle("primary", solved);
    kindBtn.innerHTML = `<span>${n}×${n} ${LEVELS[game.level]}</span>${icons.back}`;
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

  function load(): Whittle | undefined {
    try {
      return Whittle.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  const create = (op: number, size: number, top: number, level: number) => new Whittle(op, size, top, level, ...randomSeed());

  function open(next: Whittle) {
    endDrag();
    game?.free();
    game = next;
    times = game.op === MULTIPLY;
    n = game.size;
    numbers = game.numbers();
    totals = game.totals();
    cursor = 0;
    lastTap = null;
    quiet();
    build();
    paint();
    persist();
    sounds();
  }

  function newGame(op = game.op, size = game.size, top = game.top, level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.solved ? game.save() : null;
    open(create(op, size, top, level));
    if (previous) {
      announce("New puzzle");
      say("", {
        label: "Restore last puzzle",
        run: () => {
          const old = Whittle.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- New puzzle ---------- */
  const pick = { op: 0, size: 0, top: 0, level: 0 };
  const PICKS = Object.keys(pick) as (keyof typeof pick)[];

  function paintPick() {
    const { low, tops } = OPS[pick.op];
    root.querySelectorAll("[data-top]").forEach((b, k) => (b.textContent = `${low}–${tops[k]}`));
    for (const name of PICKS) {
      root.querySelectorAll(`[data-${name}]`).forEach((b, k) => b.setAttribute("aria-pressed", String(k === pick[name])));
    }
  }

  function choose() {
    pick.op = game.op;
    pick.size = Math.max(0, SIZES.indexOf(game.size));
    pick.top = Math.max(0, OPS[game.op].tops.indexOf(game.top));
    pick.level = game.level;
    paintPick();
    newDialog.showModal();
  }

  /* ---------- Moves ---------- */
  /** `at` is the square that changed, or one of them. */
  function changed(at: number, sound: Sound) {
    quiet();
    if (game.solved) {
      ripple(cells, n, at);
      say("Solved!");
      play("win");
    }
    paint();
    persist();
    sounds(sound);
  }

  const soundOf = (mark: number): Sound => (mark === OUT ? "place" : mark === KEEP ? "note" : "erase");
  let lastTap: { cell: number; at: number } | null = null;

  function put(i: number, mark: number) {
    if (game.solved) return;
    // Keeping takes two taps, but only one undo.
    const now = performance.now();
    const again = lastTap?.cell === i && now - lastTap.at < TAPS_MS;
    const before = game.marks()[i];
    // Back where it started, there's no move left for the next tap to be part of.
    const moved = again ? game.remark(Uint32Array.of(i), mark) : game.mark(Uint32Array.of(i), mark);
    if (before === mark) return;
    lastTap = moved ? { cell: i, at: now } : null;
    changed(i, soundOf(mark));
    if (keys && !game.solved) announce(MARKS[mark]);
  }

  /** Crossed out, kept, and back to undecided, either way around. */
  const cycle = (i: number, by: 1 | -1) => put(i, (game.marks()[i] + by + 3) % 3);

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
      const { squares, mark } = hint;
      if (game.mark(squares, mark)) changed(squares[0], soundOf(mark));
      return;
    }
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: hint.mark === OUT ? "Cross out" : "Keep", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    const found = game.hint();
    if (!found) {
      // Nothing sound follows from a wrong square, so that comes first.
      say("Wrong square on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [mark, reason, line] = found;
    hint = { mark, reason, line, squares: found.slice(3), explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  // A press that stays on its square steps through the marks. One that leaves it marks the
  // undecided squares it passes over: the same as the square it began on, or if that's
  // undecided, crossed out, and with the right button, kept. It never replaces a mark, so a
  // drag that strays does no harm.
  let drag: { id: number; from: number; mark: number; back: boolean; over: Set<number>; x: number; y: number; moved: boolean; held: boolean } | null = null;
  let hold: number | undefined;

  function cellAt(clientX: number, clientY: number) {
    const r = boardEl.getBoundingClientRect();
    const x = Math.floor(((clientX - r.left) / r.width) * n);
    const y = Math.floor(((clientY - r.top) / r.height) * n);
    return x >= 0 && x < n && y >= 0 && y < n ? y * n + x : -1;
  }

  function endDrag() {
    clearTimeout(hold);
    drag = null;
  }

  function dragTo(x: number, y: number) {
    if (!drag) return;
    const { over } = drag;
    const marks = game.marks();
    const pass = (i: number) => {
      if (i >= 0 && marks[i] === OPEN) over.add(i);
    };
    pass(drag.from);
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
    const back = e.button === 2;
    const mark = game.marks()[i] || (back ? KEEP : OUT);
    drag = { id: e.pointerId, from: i, mark, back, over: new Set(), x: e.clientX, y: e.clientY, moved: false, held: false };
    if (back) return;
    hold = window.setTimeout(() => {
      if (!drag) return;
      drag.held = true;
      cycle(i, -1);
      navigator.vibrate?.(8);
    }, LONG_PRESS_MS);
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
    const { from, mark, back, over, moved, held } = drag;
    endDrag();
    if (held) return;
    if (!moved) return cycle(from, back ? -1 : 1);
    lastTap = null;
    if (over.size && game.mark(Uint32Array.from(over), mark)) changed([...over].pop()!, soundOf(mark));
    else paint();
  });
  boardEl.addEventListener("pointercancel", () => {
    endDrag();
    paint();
  });
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".wh-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-op], [data-size], [data-top], [data-level]");
    if (!t) return;
    const picked = PICKS.find((name) => t.dataset[name]);
    if (picked) {
      pick[picked] = Number(t.dataset[picked]);
      return paintPick();
    }
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "kind": choose(); break;
      case "start":
        newDialog.close();
        newGame(pick.op, SIZES[pick.size], OPS[pick.op].tops[pick.top], pick.level);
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
        const x = ((cursor % n) + move[0] + n) % n;
        const y = (Math.floor(cursor / n) + move[1] + n) % n;
        cursor = y * n + x;
      }
      keys = true;
      paint();
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    const mark = { x: OUT, k: KEEP, Backspace: OPEN, Delete: OPEN }[k];
    if (mark !== undefined) {
      keys = true;
      put(cursor, mark);
      return e.preventDefault();
    }
    switch (k) {
      case " ":
      case "Enter":
        keys = true;
        cycle(cursor, e.shiftKey ? -1 : 1);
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
  const saved = load();
  open(saved && !saved.solved ? saved : create(saved?.op ?? 0, saved?.size ?? SIZES[0], saved?.top ?? OPS[0].tops[0], saved?.level ?? 0));

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
