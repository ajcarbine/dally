import "./lightup.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { light } from "../lights";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, ripple, store } from "../ui";
import { LightUp, randomSeed } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

/** Short side first. Long boards turn sideways where the screen is wide. */
const SIZES = [[7, 7], [10, 10], [10, 14]];
const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const WIDE = "(min-width: 760px), (orientation: landscape) and (max-height: 520px)"; // as in lightup.css

const SAVE_KEY = "dally.lightup";
const OPTIONS_KEY = "dally.lightup.options";
const LONG_PRESS_MS = 340;
/** Taps on one square closer together than this are one move. */
const TAPS_MS = 1000;

const OPTIONS = {
  clashes: { label: "Mark broken rules", on: true },
  done: { label: "Dim finished numbers", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Space / Shift+Space", "Next / previous state"],
  ["L / X", "Light / rule out"],
  ["Backspace", "Clear"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
];

// From the Rust core, where a light is a bulb: what a square holds, what it is, and the reasons for a hint.
const EMPTY = 0, BULB = 1, MARK = 2;
const STATES = ["empty", "light", "ruled out"];
const OPEN = 0, NUMBER = 2; // walls with a number are this and up
const NEEDED = 0, ONLY = 1, FULL = 2, BLOCKS = 3, CHAIN = 4;

interface Hint {
  reason: number;
  /** `BULB` or `MARK`, for every square in it. */
  what: number;
  /** The dark square it follows from, or -1. */
  dark: number;
  /** The numbered walls it follows from. */
  numbers: number[];
  squares: Uint32Array;
  /** First press says where to look; the second explains. */
  explained: boolean;
}

export function mountLightUp(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game lightup">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Light Up</h1>
        <button class="btn lu-kind" data-act="kind" aria-haspopup="dialog" title="Size and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="lu-play">
        <div class="lu-stage">
          <div class="lu-board" role="grid" tabindex="0" aria-label="Light Up board"></div>
        </div>
        <div class="lu-panel">
          ${messageHtml}
          <div class="lu-tools">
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
         <ul class="lu-legend">
           <li><i class="lu lit bulb">${light}</i> Light</li>
           <li><i class="lu mark"></i> Ruled out</li>
           <li><i class="lu"></i> Dark</li>
           <li><i class="lu lit"></i> Lit</li>
           <li><b>Tap</b> Light, ruled out, empty</li>
           <li><b>Hold or right-click</b> Ruled out, light, empty</li>
           <li><b>Drag</b> Rule out several, or clear them</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options lu-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="segmented" role="group" aria-label="Size">${[0, 1, 2].map((k) => `<button data-size="${k}"></button>`).join("")}</div>
          <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".lightup");
  const playEl = $(".lu-play");
  const boardEl = $(".lu-board");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.lu-new)");
  const newDialog = $<HTMLDialogElement>(".lu-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, checkBtn, newBtn] = ["undo", "redo", "hint", "check", "new"].map(button);
  const kindBtn = button("kind");
  const wide = matchMedia(WIDE);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: LightUp;
  let w = 0, h = 0;
  let walls: Uint8Array = new Uint8Array();
  let cursor = 0; // where the arrow keys are
  let keys = false; // show the cursor only while the keyboard is in use
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /** Width and height, for this screen. */
  const shape = (k: number) => (wide.matches ? [...SIZES[k]].reverse() : SIZES[k]);
  const sizeOf = (g: LightUp) => Math.max(0, SIZES.findIndex(([a, b]) => a * b === g.width * g.height));

  /** What to look for. The board shows where. */
  function nudge({ reason }: Hint): string {
    if (reason === NEEDED || reason === FULL) return "One number";
    if (reason === ONLY) return "One dark square";
    if (reason === BLOCKS) return "Where light would reach";
    return reason === CHAIN ? "Finishing a number" : "Shared squares";
  }

  function explain({ reason, what, dark, numbers, squares }: Hint): string {
    const [first, second] = numbers.map((c) => walls[c] - NUMBER);
    if (reason === NEEDED) return `The ${first} needs every square left`;
    if (reason === ONLY) return squares[0] === dark ? "Nothing else can light this square" : "Only place that can light the dashed square";
    if (reason === FULL) return first ? `The ${first} has all its lights` : "A 0 has no lights";
    if (reason === BLOCKS) return dark < 0 ? `A light here would leave the ${first} short` : "With a light here, nothing could reach the dashed square";
    if (reason === CHAIN) {
      const finished = numbers.length - (dark < 0 ? 1 : 0);
      const start = `A light here would finish ${finished > 1 ? "numbers" : `the ${first}`}, and then `;
      return start + (dark < 0 ? `the ${walls[numbers[finished]] - NUMBER} would be short` : "nothing could reach the dashed square");
    }
    if (dark >= 0) return `Otherwise the ${first} can't be finished with the dashed square lit`;
    return first === second ? `Otherwise both ${first}s can't be finished` : `Otherwise the ${first} and the ${second} can't both be finished`;
  }

  /* ---------- Board ---------- */
  let cells: HTMLElement[] = [];

  function build() {
    cells = Array.from({ length: w * h }, (_, i) => {
      const c = document.createElement("div");
      c.id = `lu${i}`;
      c.setAttribute("role", "gridcell");
      if (walls[i] >= NUMBER) c.innerHTML = `<b>${walls[i] - NUMBER}</b>`;
      return c;
    });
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
    // Squares a drag has passed over show what letting go would do. It never touches a bulb.
    if (drag?.moved) for (const i of drag.over) board[i] = drag.what;
    const solved = game.solved;
    const explained = hint?.explained ? hint : null;
    const keyed = new Set(hint?.squares);
    const from = new Set(explained?.numbers);
    if (explained && explained.dark >= 0) from.add(explained.dark);
    const lit = new Set(game.lit());
    // Check's answer stands alone: a square that breaks a rule isn't always the wrong one.
    const clashes = new Set(options.clashes && !drag?.moved && !wrong.size ? game.clashes() : []);
    const done = new Set(options.done && !hint ? game.done() : []);

    cells.forEach((c, i) => {
      const wall = walls[i] !== OPEN;
      const what = explained && keyed.has(i) ? explained.what : board[i];
      let cls = "lu";
      if (wall) cls += " wall";
      if (lit.has(i) || what === BULB) cls += " lit";
      if (what) cls += what === BULB ? " bulb" : " mark";
      if (wall && clashes.has(i)) cls += " clash";
      else if (wall && done.has(i)) cls += " done";
      if (wrong.has(i) || (!wall && clashes.has(i))) cls += " bad";
      if (keyed.has(i)) cls += " key";
      else if (from.has(i)) cls += " from";
      if (keys && !solved && i === cursor) cls += " cursor";
      // Left alone if it's the same, so nothing on it starts again.
      if (c.className !== cls) {
        c.className = cls;
        if (!wall) c.innerHTML = what === BULB ? light : "";
      }

      const says = [`Row ${Math.floor(i / w) + 1}, column ${(i % w) + 1}`];
      if (wall) says.push(walls[i] >= NUMBER ? `wall, ${walls[i] - NUMBER}` : "wall");
      else {
        if (board[i]) says.push(STATES[board[i]]);
        if (board[i] !== BULB) says.push(lit.has(i) ? "lit" : "dark");
      }
      if (clashes.has(i)) says.push("breaks a rule");
      if (wrong.has(i)) says.push("wrong");
      c.setAttribute("aria-label", says.join(", "));
    });

    boardEl.classList.toggle("solved", solved);
    boardEl.setAttribute("aria-activedescendant", `lu${cursor}`);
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

  function load(): LightUp | undefined {
    try {
      return LightUp.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  function create(k: number, level: number): LightUp {
    const [x, y] = shape(k);
    return new LightUp(x, y, level, ...randomSeed());
  }

  function open(next: LightUp) {
    endDrag();
    game?.free();
    game = next;
    w = game.width;
    h = game.height;
    walls = game.walls();
    cursor = 0;
    lastTap = null;
    quiet();
    build();
    paint();
    persist();
    sounds();
  }

  function newGame(k = sizeOf(game), level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.solved ? game.save() : null;
    open(create(k, level));
    if (previous) {
      announce("New puzzle");
      say("", {
        label: "Restore last puzzle",
        run: () => {
          const old = LightUp.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- New puzzle ---------- */
  let pick = { size: 0, level: 0 };

  function paintPick() {
    const mark = (b: HTMLElement, on: boolean) => b.setAttribute("aria-pressed", String(on));
    root.querySelectorAll<HTMLElement>("[data-size]").forEach((b, k) => {
      b.textContent = shape(k).join("×");
      mark(b, k === pick.size);
    });
    root.querySelectorAll<HTMLElement>("[data-level]").forEach((b, k) => mark(b, k === pick.level));
  }

  function choose() {
    pick = { size: sizeOf(game), level: game.level };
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

  const soundOf = (what: number): Sound => (what === BULB ? "place" : what === MARK ? "note" : "erase");
  let lastTap: { cell: number; at: number } | null = null;

  function put(i: number, what: number) {
    if (game.solved || walls[i] !== OPEN) return;
    // A mark takes two taps, but only one undo.
    const now = performance.now();
    const again = lastTap?.cell === i && now - lastTap.at < TAPS_MS;
    const before = game.board()[i];
    // Back where it started, there's no move left for the next tap to be part of.
    const moved = again ? game.refill(Uint32Array.of(i), what) : game.fill(Uint32Array.of(i), what);
    if (before === what) return;
    lastTap = moved ? { cell: i, at: now } : null;
    changed(i, soundOf(what));
    if (keys && !game.solved) announce(STATES[what]);
  }

  /** Bulb, mark, and back to empty, either way around. */
  const cycle = (i: number, by: 1 | -1) => put(i, (game.board()[i] + by + 3) % 3);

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
      const { squares, what } = hint;
      lastTap = null;
      game.fill(squares, what);
      return changed(squares[0], soundOf(what));
    }
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: hint.what === BULB ? "Place" : "Rule out", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    const found = game.hint();
    if (!found) {
      // Nothing sound follows from a wrong square, so that comes first.
      say("Wrong square on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [reason, what, dark, n] = found;
    hint = { reason, what, dark: dark - 1, numbers: [...found.subarray(4, 4 + n)], squares: found.slice(4 + n), explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  // A press that stays on its square steps through its states. One that leaves it marks the
  // empty dark squares it passes over, or clears marks if it started on one. It never touches
  // a bulb, so a drag that strays does no harm.
  let drag: { id: number; from: number; what: number; back: boolean; over: Set<number>; x: number; y: number; moved: boolean; held: boolean } | null = null;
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
    const { what, over } = drag;
    const board = game.board();
    const lit = new Set(game.lit());
    const pass = (i: number) => {
      if (i < 0 || walls[i] !== OPEN) return;
      if (what === MARK ? board[i] === EMPTY && !lit.has(i) : board[i] === MARK) over.add(i);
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
    const what = game.board()[i] === MARK ? EMPTY : MARK;
    drag = { id: e.pointerId, from: i, what, back: e.button === 2, over: new Set(), x: e.clientX, y: e.clientY, moved: false, held: false };
    if (e.button === 2) return;
    hold = window.setTimeout(() => {
      if (!drag || walls[i] !== OPEN) return;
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
    const { from, what, back, over, moved, held } = drag;
    endDrag();
    if (held) return;
    if (!moved) return cycle(from, back ? -1 : 1);
    lastTap = null;
    if (over.size && game.fill(Uint32Array.from(over), what)) changed([...over].pop()!, soundOf(what));
    else paint();
  });
  boardEl.addEventListener("pointercancel", () => {
    endDrag();
    paint();
  });
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".lu-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-size], [data-level]");
    if (!t) return;
    if (t.dataset.size) pick.size = Number(t.dataset.size);
    if (t.dataset.level) pick.level = Number(t.dataset.level);
    if (t.dataset.size || t.dataset.level) return paintPick();
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "kind": choose(); break;
      case "start":
        newDialog.close();
        newGame(pick.size, pick.level);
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
    switch (k) {
      case " ":
      case "Enter":
        keys = true;
        cycle(cursor, e.shiftKey ? -1 : 1);
        break;
      case "Backspace":
      case "Delete":
        keys = true;
        put(cursor, EMPTY);
        break;
      case "l":
      case "x":
        keys = true;
        put(cursor, k === "l" ? BULB : MARK);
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
  open(saved && !saved.solved ? saved : create(saved ? sizeOf(saved) : 0, saved?.level ?? 0));

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    wide.removeEventListener("change", paintPick);
    game.free();
  };
}
