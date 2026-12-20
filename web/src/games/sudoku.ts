import "./sudoku.css";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { randomSeed, Sudoku } from "../wasm";

// No timer, score, streak or mistake count: only the puzzle in play is saved.

const LEVELS = ["Easy", "Medium", "Hard", "Expert"];
const SAVE_KEY = "dally.sudoku.v1";
const OPTIONS_KEY = "dally.sudoku.options";
const LONG_PRESS_MS = 340;

const OPTIONS = {
  tidy: { label: "Clear notes a new digit rules out", on: true },
  same: { label: "Highlight matching digits", on: true },
  shade: { label: "Shade the row, column and box", on: true },
  clashes: { label: "Mark repeated digits", on: true },
  left: { label: "Keypad on the left (wide screens)", on: false },
};
type Option = keyof typeof OPTIONS;

const KEYS = [
  ["Arrows", "Move (Shift selects more)"],
  ["1–9", "Fill in (Shift for a note)"],
  ["Space", "Notes on or off"],
  ["Backspace", "Erase"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["A", "Fill in all notes"],
  ["N", "New puzzle"],
];

// Technique codes from the Rust core.
const HIDDEN_SINGLE = 0, NAKED_SINGLE = 1, LOCKED = 2, NAKED_PAIR = 3, HIDDEN_PAIR = 4;
const NAKED_TRIPLE = 5, HIDDEN_TRIPLE = 6, X_WING = 7, XY_WING = 8, SWORDFISH = 9;

interface Hint {
  technique: number;
  houses: number[];
  cells: number[];
  digits: number[];
  place: number;
  eliminated: Uint16Array;
  marks: Uint16Array;
  /** First press says where to look; the second explains. */
  explained: boolean;
}

interface Action {
  label: string;
  run: () => void;
}

const DIGITS = [1, 2, 3, 4, 5, 6, 7, 8, 9];
const has = (set: number, d: number) => (set & (1 << (d - 1))) !== 0;
const houseName = (h: number) => (h < 9 ? "row" : h < 18 ? "column" : "box");
const inHouse = (h: number, i: number) => {
  const r = Math.floor(i / 9), c = i % 9;
  if (h < 9) return r === h;
  if (h < 18) return c === h - 9;
  return Math.floor(r / 3) * 3 + Math.floor(c / 3) === h - 18;
};
const sees = (a: number, b: number) => {
  const ra = Math.floor(a / 9), rb = Math.floor(b / 9), ca = a % 9, cb = b % 9;
  return ra === rb || ca === cb || (Math.floor(ra / 3) === Math.floor(rb / 3) && Math.floor(ca / 3) === Math.floor(cb / 3));
};
const list = (ds: number[]) => (ds.length < 2 ? ds.join("") : `${ds.slice(0, -1).join(", ")} and ${ds.at(-1)}`);

function nudge(h: Hint): string {
  const house = houseName(h.houses[0] ?? 0), d = list(h.digits);
  switch (h.technique) {
    case HIDDEN_SINGLE: return `A digit has only one place left in this ${house}.`;
    case NAKED_SINGLE: return `A square in this ${house} has only one digit left.`;
    case LOCKED: return `Look at where ${d} can go in this ${house}.`;
    case NAKED_PAIR: return `There's a naked pair in this ${house}.`;
    case HIDDEN_PAIR: return `There's a hidden pair in this ${house}.`;
    case NAKED_TRIPLE: return `There's a naked triple in this ${house}.`;
    case HIDDEN_TRIPLE: return `There's a hidden triple in this ${house}.`;
    case X_WING: return `There's an X-wing on ${d}.`;
    case SWORDFISH: return `There's a swordfish on ${d}.`;
    case XY_WING: return `There's an XY-wing that rules out a ${d}.`;
    default: return `There's an XYZ-wing that rules out a ${d}.`;
  }
}

function explain(h: Hint): string {
  const house = houseName(h.houses[0] ?? 0), d = list(h.digits);
  switch (h.technique) {
    case HIDDEN_SINGLE: return `${d} has nowhere else to go in this ${house}.`;
    case NAKED_SINGLE: return `Only ${d} is left for this square.`;
    case LOCKED: {
      const other = houseName(h.houses[1]);
      return `In this ${house}, ${d} must be in this ${other}, so it's out of the rest of the ${other}.`;
    }
    case NAKED_PAIR:
    case NAKED_TRIPLE: return `These squares take ${d} between them, so the rest of the ${house} can't.`;
    case HIDDEN_PAIR:
    case HIDDEN_TRIPLE: return `In this ${house}, ${d} only fit in these squares, so nothing else goes there.`;
    case X_WING:
    case SWORDFISH: {
      const n = h.technique === X_WING ? "two" : "three";
      const cross = house === "row" ? "columns" : "rows";
      return `These ${house}s put ${d} in the same ${n} ${cross}, so it's out of the rest of those ${cross}.`;
    }
    default: return `One of these squares has to be ${d}, so a square that sees them all can't be.`;
  }
}

function loadOptions(): Record<Option, boolean> {
  const opts = Object.fromEntries(Object.entries(OPTIONS).map(([k, o]) => [k, o.on])) as Record<Option, boolean>;
  try {
    const saved = JSON.parse(localStorage.getItem(OPTIONS_KEY) ?? "{}");
    for (const k of Object.keys(opts) as Option[]) if (typeof saved[k] === "boolean") opts[k] = saved[k];
  } catch {
    // Unreadable options: the defaults are fine.
  }
  return opts;
}

function store(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Private window or blocked storage: play on, it just isn't remembered.
  }
}

export function mountSudoku(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string, extra = "") =>
    `<button class="btn" data-act="${act}" title="${label} (${key})" ${extra}>${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game sudoku">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Sudoku</h1>
        <div class="segmented" role="group" aria-label="New puzzle by difficulty">
          ${LEVELS.map((l, i) => `<button data-level="${i}" title="New ${l.toLowerCase()} puzzle">${l}</button>`).join("")}
        </div>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
      </div>
      <div class="su-play">
        <div class="su-stage">
          <div class="su-board" role="grid" tabindex="0" aria-label="Sudoku grid" aria-multiselectable="true"></div>
        </div>
        <div class="su-panel">
          <div class="su-message"><p role="status"></p><div class="su-actions"></div></div>
          <div class="su-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("notes", icons.pencil, "Notes", "Space", `aria-pressed="false"`)}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("check", icons.check, "Check", "C")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
          <div class="su-pad" role="group" aria-label="Digits">
            ${DIGITS.map((d) => `<button data-digit="${d}" aria-pressed="false"><span>${d}</span></button>`).join("")}
            <button data-act="erase" aria-label="Erase" title="Erase (Backspace)">${icons.erase}</button>
          </div>
        </div>
      </div>
      <dialog class="su-options" aria-label="Options">
        <div class="su-sheet">
          <header><h2>Options</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="su-row">
            <button class="btn" data-act="fill">Fill in all notes</button>
            <button class="btn" data-act="restart">Start over</button>
          </div>
          ${Object.entries(OPTIONS)
            .map(([k, o]) => `<label><span>${o.label}</span><input type="checkbox" role="switch" data-option="${k}" /></label>`)
            .join("")}
          <dl>${KEYS.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join("")}</dl>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".sudoku");
  const boardEl = $(".su-board");
  const padEl = $(".su-pad");
  const textEl = $(".su-message p");
  const actionsEl = $(".su-actions");
  const dialog = $<HTMLDialogElement>(".su-options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, notesBtn, hintBtn, checkBtn] = ["undo", "redo", "notes", "hint", "check"].map(button);
  const digitBtns = DIGITS.map((d) => $<HTMLButtonElement>(`[data-digit="${d}"]`));

  let game!: Sudoku;
  let givens: Uint8Array = new Uint8Array(81);
  let values: Uint8Array = new Uint8Array(81);
  const options = loadOptions();
  const selection = new Set<number>();
  let cursor = 40; // where the arrow keys move from
  let armed = 0; // digit picked before its square; never set while squares are selected
  let noteMode = false;
  let switched = false; // a second click on the selected square has switched notes
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /* ---------- Board ---------- */
  const cells = Array.from({ length: 81 }, (_, i) => {
    const c = document.createElement("div");
    c.id = `sq${i}`;
    c.setAttribute("role", "gridcell");
    return c;
  });
  boardEl.replaceChildren(
    ...Array.from({ length: 9 }, (_, r) => {
      const row = document.createElement("div");
      row.setAttribute("role", "row");
      row.append(...cells.slice(r * 9, r * 9 + 9));
      return row;
    }),
  );
  const shown: string[] = new Array(81).fill("");

  function paint() {
    values = game.values();
    const notes = game.notes();
    const solved = game.solved;
    const clashes = new Set(options.clashes ? game.clashes() : []);
    const only = selection.size === 1 ? [...selection][0] : -1;
    const focus = armed || (only >= 0 ? values[only] : 0);
    const explained = hint?.explained ? hint : null;
    // A nudge shows one house at most, and none for patterns that span the board.
    const houses = explained?.houses ?? (hint && hint.technique <= HIDDEN_TRIPLE ? hint.houses.slice(0, 1) : []);

    for (let i = 0; i < 81; i++) {
      const v = values[i];
      const struck = explained?.eliminated[i] ?? 0;
      const inPattern = explained?.cells.includes(i) ?? false;
      // An explanation is about what each square can hold, so show that even without notes.
      const marks = explained && !explained.place && (struck || inPattern) ? explained.marks[i] : notes[i];

      let cls = "sq";
      if (givens[i]) cls += " given";
      if (selection.has(i)) cls += " sel";
      else if (options.shade && !hint && only >= 0 && sees(i, only)) cls += " peer";
      if (options.same && v && v === focus) cls += " same";
      if (clashes.has(i)) cls += " clash";
      if (wrong.has(i)) cls += " wrong";
      if (houses.some((h) => inHouse(h, i))) cls += " look";
      if (inPattern) cls += " key";
      if (struck) cls += " target";

      let html = "";
      let label = "empty";
      if (v) {
        html = `<b>${v}</b>`;
        label = `${v}${givens[i] ? ", given" : ""}${clashes.has(i) ? ", repeated" : ""}${wrong.has(i) ? ", doesn't fit" : ""}`;
      } else if (marks) {
        html = DIGITS.map((d) => {
          if (!has(marks, d)) return "<i></i>";
          const c = has(struck, d) ? "out" : options.same && d === focus ? "same" : "";
          return `<i class="${c}">${d}</i>`;
        }).join("");
        label = `notes ${DIGITS.filter((d) => has(marks, d)).join(" ")}`;
      }

      const state = `${cls}|${html}`;
      if (shown[i] === state) continue;
      shown[i] = state;
      const c = cells[i];
      c.className = cls;
      c.innerHTML = html;
      c.setAttribute("aria-label", `Row ${Math.floor(i / 9) + 1}, column ${(i % 9) + 1}, ${label}`);
      c.setAttribute("aria-selected", String(selection.has(i)));
    }

    boardEl.classList.toggle("solved", solved);
    if (selection.size) boardEl.setAttribute("aria-activedescendant", `sq${cursor}`);
    else boardEl.removeAttribute("aria-activedescendant");

    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = solved;
    notesBtn.classList.toggle("on", noteMode);
    notesBtn.setAttribute("aria-pressed", String(noteMode));
    padEl.classList.toggle("notes", noteMode || selection.size > 1);
    digitBtns.forEach((b, k) => {
      b.classList.toggle("done", values.filter((v) => v === k + 1).length >= 9);
      b.setAttribute("aria-pressed", String(armed === k + 1));
    });
    root.querySelectorAll<HTMLButtonElement>("[data-level]").forEach((b) =>
      b.setAttribute("aria-pressed", String(Number(b.dataset.level) === game.level)),
    );
    screen.classList.toggle("left", options.left);
  }

  function flash(list: Iterable<number>, name: "flash" | "deny") {
    for (const i of list) {
      cells[i].getAnimations().forEach((a) => a.cancel());
      if (name === "flash") {
        cells[i].animate([{ backgroundColor: "var(--su-flash)" }, {}], { duration: 500, easing: "ease-out" });
      } else if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
        cells[i].animate(
          [{ transform: "none" }, { transform: "translateX(-3px)" }, { transform: "translateX(3px)" }, { transform: "none" }],
          { duration: 180 },
        );
      }
    }
  }

  /* ---------- Messages ---------- */
  function say(text: string, ...actions: Action[]) {
    textEl.textContent = text;
    actionsEl.replaceChildren(
      ...actions.map(({ label, run }) => {
        const b = document.createElement("button");
        b.className = "btn";
        b.textContent = label;
        b.addEventListener("click", run);
        return b;
      }),
    );
  }

  /** Drop whatever was being pointed out. */
  function quiet() {
    hint = null;
    wrong = new Set();
    say("");
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function open(next: Sudoku) {
    game?.free();
    game = next;
    givens = game.givens();
    selection.clear();
    armed = 0;
    quiet();
    paint();
    persist();
  }

  function newGame(level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game?.canUndo && !game.solved ? game.save() : null;
    open(new Sudoku(level, ...randomSeed()));
    if (previous) {
      say("New puzzle started.", {
        label: "Go back",
        run: () => {
          const old = Sudoku.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- Selection ---------- */
  function select(list: Iterable<number>) {
    armed = 0;
    switched = false;
    selection.clear();
    for (const i of list) {
      selection.add(i);
      cursor = i;
    }
    paint();
  }

  function arm(d: number) {
    selection.clear();
    armed = armed === d ? 0 : d;
    paint();
  }

  /* ---------- Moves ---------- */
  function changed(ok: boolean, touched: Iterable<number> = []) {
    if (!ok) return flash(touched, "deny");
    quiet();
    const full = game.values().every((v) => v > 0);
    if (armed && game.values().filter((v) => v === armed).length === 9) armed = 0;
    if (game.solved) {
      selection.clear();
      armed = 0;
      say("Solved!", { label: "New puzzle", run: () => newGame() });
    } else if (full) {
      say("Every square is filled, but something doesn't fit.", { label: "Show me", run: check });
    }
    paint();
    persist();
  }

  function enter(list: number[], d: number, asNote: boolean) {
    changed(asNote ? game.toggleNote(Uint32Array.from(list), d) : game.place(list[0], d, options.tidy), list);
  }

  function digit(d: number, asNote = false) {
    if (game.solved) return;
    if (!selection.size) return arm(d);
    // One digit can't belong in several squares picked together, so there it's always a note.
    enter([...selection], d, asNote || noteMode || selection.size > 1);
  }

  function erase() {
    if (selection.size) changed(game.erase(Uint32Array.from(selection)));
  }

  function step(move: () => Uint32Array) {
    const before = values;
    const touched = move();
    if (!touched.length) return;
    changed(true);
    // Take the selection to where the change happened.
    const digits = [...touched].filter((i) => before[i] !== values[i]);
    const target = digits.length === 1 ? digits : touched.length === 1 ? [...touched] : [];
    if (target.length && !armed && !game.solved) select(target);
    flash(touched, "flash");
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  function toggleNotes() {
    noteMode = !noteMode;
    paint();
  }

  /* ---------- Help ---------- */
  function check() {
    if (game.solved) return;
    quiet();
    wrong = new Set(game.mistakes());
    if (!wrong.size) {
      say("Nothing wrong so far.");
    } else {
      const one = wrong.size === 1;
      const list = Uint32Array.from(wrong);
      say(one ? "This digit doesn't fit." : "These digits don't fit.", {
        label: one ? "Clear it" : "Clear them",
        run: () => changed(game.erase(list)),
      });
    }
    paint();
  }

  function nextHint() {
    if (game.solved) return;
    if (hint?.explained) return changed(game.applyHint(options.tidy));
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: hint.place ? `Place ${hint.place}` : "Cross out", run: nextHint });
      if (hint.place) select(hint.cells);
      else select([]);
      return;
    }
    quiet();
    const h = game.hint();
    if (!h) {
      // Nothing sound follows from a wrong digit, so that comes first.
      say("Something already placed doesn't fit.", { label: "Show me", run: check });
      return paint();
    }
    const digits = h.digits;
    hint = {
      technique: h.technique,
      houses: [...h.houses()],
      cells: [...h.cells()],
      digits: DIGITS.filter((d) => has(digits, d)),
      place: h.place,
      eliminated: h.eliminated(),
      marks: h.marks(),
      explained: false,
    };
    h.free();
    say(nudge(hint), { label: "Show me", run: nextHint });
    paint();
  }

  /* ---------- Pointer ---------- */
  const cellAt = (e: PointerEvent) => {
    const r = boardEl.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * 9);
    const y = Math.floor(((e.clientY - r.top) / r.height) * 9);
    return x >= 0 && x < 9 && y >= 0 && y < 9 ? y * 9 + x : -1;
  };

  // Clicks on one square go: select it, switch notes on or off, then unselect it with notes off.
  // `again`: the press began on the square already selected.
  let drag: { id: number; last: number; again: boolean } | null = null;

  boardEl.addEventListener("pointerdown", (e) => {
    const i = cellAt(e);
    if (i < 0 || e.button !== 0 || !e.isPrimary || game.solved) return;
    if (armed) {
      const v = values[i];
      if (v && v !== armed) arm(v); // pick up the digit under the finger instead
      else enter([i], armed, noteMode);
      return;
    }
    boardEl.setPointerCapture(e.pointerId);
    const adding = e.shiftKey || e.ctrlKey || e.metaKey;
    drag = { id: e.pointerId, last: i, again: !adding && selection.size === 1 && selection.has(i) };
    if (drag.again) return;
    if (adding && selection.has(i)) select([...selection].filter((c) => c !== i));
    else select(adding ? [...selection, i] : [i]);
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const i = cellAt(e);
    if (i < 0 || i === drag.last) return;
    drag.last = i;
    drag.again = false;
    if (!selection.has(i)) select([...selection, i]);
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    if (drag.again) {
      if (switched) {
        noteMode = false;
        select([]);
      } else {
        switched = true;
        toggleNotes();
      }
    }
    drag = null;
  });
  boardEl.addEventListener("pointercancel", () => (drag = null));

  // Holding a digit arms it even while a square is selected.
  let hold: number | undefined;
  let held = false;
  padEl.addEventListener("pointerdown", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("[data-digit]");
    held = false;
    clearTimeout(hold);
    if (!b || e.button !== 0) return;
    hold = window.setTimeout(() => {
      held = true;
      armed = 0;
      arm(Number(b.dataset.digit));
      navigator.vibrate?.(8);
    }, LONG_PRESS_MS);
  });
  for (const end of ["pointerup", "pointerleave", "pointercancel"]) padEl.addEventListener(end, () => clearTimeout(hold));

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".su-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target === dialog) return dialog.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-level], [data-digit]");
    if (!t) {
      if (!target.closest(".su-board, .su-panel, .topbar, dialog")) select([]);
      return;
    }
    if (t.dataset.level) return newGame(Number(t.dataset.level));
    if (t.dataset.digit) {
      // The click that ends a long press has already done its job.
      if (held && e.detail > 0) held = false;
      else digit(Number(t.dataset.digit), e.shiftKey);
      return;
    }
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": dialog.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "notes": toggleNotes(); break;
      case "hint": nextHint(); break;
      case "check": check(); break;
      case "new": newGame(); break;
      case "erase": erase(); break;
      case "fill": dialog.close(); changed(game.fillNotes()); break;
      case "restart": dialog.close(); changed(game.restart()); break;
    }
  });

  dialog.querySelectorAll<HTMLInputElement>("[data-option]").forEach((box) => {
    const key = box.dataset.option as Option;
    box.checked = options[key];
    box.addEventListener("change", () => {
      options[key] = box.checked;
      store(OPTIONS_KEY, JSON.stringify(options));
      paint();
    });
  });

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button")) return;

    // Read the physical key, so Shift+digit works on every layout.
    const num = /^(Digit|Numpad)(\d)$/.exec(e.code);
    if (num && (num[1] === "Digit" || /\d/.test(k))) {
      if (!e.repeat) num[2] === "0" ? erase() : digit(Number(num[2]), e.shiftKey);
      return e.preventDefault();
    }
    const arrow = ARROWS[k];
    if (arrow) {
      if (!game.solved) {
        if (selection.size || armed) {
          const x = ((cursor % 9) + arrow[0] + 9) % 9;
          const y = (Math.floor(cursor / 9) + arrow[1] + 9) % 9;
          cursor = y * 9 + x;
        }
        // Re-adding the cursor's square last keeps it the one we move from.
        select(e.shiftKey ? [...[...selection].filter((c) => c !== cursor), cursor] : [cursor]);
      }
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case "Backspace":
      case "Delete": erase(); break;
      case " ": toggleNotes(); break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "c": check(); break;
      case "a": changed(game.fillNotes()); break;
      case "n": newGame(); break;
      case "Escape": quiet(); select([]); break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  function restore(): Sudoku | undefined {
    try {
      return Sudoku.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }
  const saved = restore();
  open(saved && !saved.solved ? saved : new Sudoku(saved?.level ?? 0, ...randomSeed()));

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
