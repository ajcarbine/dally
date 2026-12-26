// The screen for games where you fill a square grid with numbers: the board, keypad, notes, ways
// of selecting squares, and hints. Sudoku and Unequal share it, so anyone who plays one can play
// the other. Each game brings its own rules, wording, and anything more it draws.
import "./digits.css";
import { appearanceButton } from "./appearance";
import { fromB64, toB64 } from "./bytes";
import { icons } from "./icons";
import { play } from "./sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, ripple, store } from "./ui";

// No timer, score, streak, or mistake count: only the puzzle in play is saved.

const LONG_PRESS_MS = 340;

/** What the screen needs from a game in the Rust core. Sets of digits have bit 0 for 1. */
export interface DigitGame {
  readonly level: number;
  readonly solved: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  givens(): Uint8Array;
  values(): Uint8Array;
  notes(): Uint16Array;
  clashes(): Uint32Array;
  mistakes(): Uint32Array;
  place(cell: number, digit: number, tidy: boolean): boolean;
  toggleNote(cells: Uint32Array, digit: number): boolean;
  erase(cells: Uint32Array): boolean;
  fillNotes(): boolean;
  restart(): boolean;
  undo(): Uint32Array;
  redo(): Uint32Array;
  hint(): CoreHint | undefined;
  applyHint(tidy: boolean): boolean;
  save(): Uint8Array;
  free(): void;
}

interface CoreHint {
  readonly technique: number;
  readonly digits: number;
  readonly place: number;
  houses(): Uint32Array;
  cells(): Uint32Array;
  eliminated(): Uint16Array;
  marks(): Uint16Array;
  free(): void;
}

export interface Hint {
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

export type DigitOption = "tidy" | "same" | "shade" | "clashes" | "left";

export interface Words {
  title: string;
  board: string;
  pad: string;
  repeated: string;
  misfit: string;
  /** Every square is filled, but not all are right. */
  full: string;
  noMistakes: string;
  mistakes: (n: number) => string;
  clear: (n: number) => string;
  /** No hint until a mistake is dealt with. */
  stuck: string;
  show: string;
  started: string;
  back: string;
}

export interface Screen<G> {
  /** The class for the game's own styles. */
  name: string;
  saveKey: string;
  optionsKey: string;
  options: Record<DigitOption, { label: string; on: boolean }>;
  keys: string[][];
  words: Words;
  /** For the top bar, between the title and the options. */
  choices: string;
  /** Any more dialogs. */
  dialogs?: string;
  size: (game: G) => number;
  /** Space between squares, as a share of a square. */
  gap?: number;
  load: (data: Uint8Array) => G | undefined;
  /** A new puzzle like this one, or the first ever. */
  create: (like?: G) => G;
  /** Whether two squares are shaded together, and whether a square is in a house. */
  sees: (a: number, b: number, n: number) => boolean;
  inHouse: (house: number, i: number, n: number) => boolean;
  /** Where to look, before the hint is explained. */
  look: (hint: Hint, i: number, n: number) => boolean;
  nudge: (hint: Hint, n: number) => string;
  explain: (hint: Hint, n: number) => string;
  /** A new puzzle is on the board. */
  opened?: (game: G, board: HTMLElement) => void;
  /** Update anything the game draws itself. The squares are next. */
  paint?: (game: G, hint: Hint | null, options: Record<DigitOption, boolean>) => void;
  /** Whether a square breaks any other rule that's marked on the board. */
  broken?: (i: number) => boolean;
  /** More for a screen reader to say about a square. */
  about?: (i: number) => string;
  /** A click on one of the game's own controls. Returns whether it was. */
  clicked?: (target: HTMLElement, start: (next: () => G) => void, game: G) => boolean;
}

const has = (set: number, d: number) => (set & (1 << (d - 1))) !== 0;
export const list = (ds: number[]) => (ds.length < 2 ? ds.join("") : `${ds.slice(0, -1).join(", ")} and ${ds.at(-1)}`);
/** Notes go in two rows, which leaves the most room for each, or three once there are nine. */
const noteColumns = (n: number) => (n < 9 ? Math.ceil(n / 2) : 3);

export function mountDigits<G extends DigitGame>(root: HTMLElement, spec: Screen<G>): () => void {
  const { words, gap = 0 } = spec;
  const tool = (act: string, icon: string, label: string, key: string, extra = "") =>
    `<button class="btn" data-act="${act}" title="${label} (${key})" ${extra}>${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game digits ${spec.name}">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>${words.title}</h1>
        ${spec.choices}
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="dg-play">
        <div class="dg-stage">
          <div class="dg-board" role="grid" tabindex="0" aria-label="${words.board}" aria-multiselectable="true"></div>
        </div>
        <div class="dg-panel">
          ${messageHtml}
          <div class="dg-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("notes", icons.pencil, "Notes", "Space", `aria-pressed="false"`)}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("check", icons.check, "Check", "C")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
          <div class="dg-pad" role="group" aria-label="${words.pad}">
            <button data-act="erase" aria-label="Erase" title="Erase (Backspace)">${icons.erase}</button>
          </div>
        </div>
      </div>
      ${optionsHtml(
        spec.options,
        `<button class="btn" data-act="fill">Fill in all notes</button>
         <button class="btn" data-act="restart">Start over</button>`,
        spec.keys,
      )}
      ${spec.dialogs ?? ""}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".digits");
  const boardEl = $(".dg-board");
  const padEl = $(".dg-pad");
  const say = messageStrip(root);
  const dialog = $<HTMLDialogElement>(".options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, notesBtn, hintBtn, checkBtn] = ["undo", "redo", "notes", "hint", "check"].map(button);
  const eraseBtn = button("erase");

  let game!: G;
  let n = 0; // squares to a side, and the highest digit
  let digits: number[] = [];
  let digitBtns: HTMLButtonElement[] = [];
  let givens: Uint8Array = new Uint8Array();
  let values: Uint8Array = new Uint8Array();
  const options = loadOptions(spec.optionsKey, spec.options);
  const selection = new Set<number>();
  let cursor = 0; // where the arrow keys move from
  let armed = 0; // digit picked before its square; never set while squares are selected
  let noteMode = false;
  let switched = false; // a second click on the selected square has switched notes
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check
  let clashes = new Set<number>(); // marked, if that option is on

  /* ---------- Board ---------- */
  let cells: HTMLElement[] = [];
  let shown: string[] = [];

  /** Make the squares and keys for a grid of this size. */
  function build() {
    digits = Array.from({ length: n }, (_, i) => i + 1);
    cells = Array.from({ length: n * n }, (_, i) => {
      const c = document.createElement("div");
      c.id = `sq${i}`;
      c.setAttribute("role", "gridcell");
      c.style.gridArea = `${Math.floor(i / n) + 1} / ${(i % n) + 1}`;
      return c;
    });
    shown = new Array(n * n).fill("");
    boardEl.replaceChildren(
      ...digits.map((_, r) => {
        const row = document.createElement("div");
        row.setAttribute("role", "row");
        row.append(...cells.slice(r * n, (r + 1) * n));
        return row;
      }),
    );
    const across = noteColumns(n);
    digitBtns = digits.map((d) => {
      const b = document.createElement("button");
      b.dataset.digit = String(d);
      b.innerHTML = `<span style="--at: ${Math.ceil(d / across)} / ${((d - 1) % across) + 1}">${d}</span>`;
      return b;
    });
    padEl.replaceChildren(...digitBtns, eraseBtn);
    screen.dataset.size = String(n);
    for (const [name, value] of Object.entries({ n, gap, across, down: Math.ceil(n / across) })) screen.style.setProperty(`--${name}`, String(value));
    cursor = Math.floor(n / 2) * n + Math.floor(n / 2);
  }

  /** One digit can't belong in several squares picked together, so there it's always a note. */
  const noting = () => noteMode || selection.size > 1;

  function paint() {
    spec.paint?.(game, hint, options);
    values = game.values();
    const notes = game.notes();
    const solved = game.solved;
    clashes = new Set(options.clashes ? game.clashes() : []);
    const only = selection.size === 1 ? [...selection][0] : -1;
    const focus = armed || (only >= 0 ? values[only] : 0);
    const explained = hint?.explained ? hint : null;
    const look = (i: number) => (explained ? explained.houses.some((h) => spec.inHouse(h, i, n)) : hint !== null && spec.look(hint, i, n));

    for (let i = 0; i < cells.length; i++) {
      const v = values[i];
      const struck = explained?.eliminated[i] ?? 0;
      const inPattern = explained?.cells.includes(i) ?? false;
      // An explanation is about what each square can hold, so show that even without notes.
      const marks = explained && !explained.place && (struck || inPattern) ? explained.marks[i] : notes[i];

      let cls = "sq";
      if (givens[i]) cls += " given";
      if (selection.has(i)) cls += " sel";
      else if (options.shade && !hint && only >= 0 && spec.sees(i, only, n)) cls += " peer";
      if (options.same && v && v === focus) cls += " same";
      if (clashes.has(i)) cls += " clash";
      if (wrong.has(i)) cls += " wrong";
      if (look(i)) cls += " look";
      if (inPattern) cls += " key";
      if (struck) cls += " target";

      let html = "";
      let label = "empty";
      if (v) {
        html = `<b>${v}</b>`;
        label = `${v}${givens[i] ? ", given" : ""}${clashes.has(i) ? `, ${words.repeated}` : ""}${wrong.has(i) ? `, ${words.misfit}` : ""}`;
      } else if (marks) {
        html = digits.map((d) => {
          if (!has(marks, d)) return "<i></i>";
          const c = has(struck, d) ? "out" : options.same && d === focus ? "same" : "";
          return `<i class="${c}">${d}</i>`;
        }).join("");
        label = `notes ${digits.filter((d) => has(marks, d)).join(" ")}`;
      }

      label += spec.about?.(i) ?? "";
      const state = `${cls}|${html}|${label}`;
      if (shown[i] === state) continue;
      shown[i] = state;
      const c = cells[i];
      c.className = cls;
      c.innerHTML = html;
      c.setAttribute("aria-label", `Row ${Math.floor(i / n) + 1}, column ${(i % n) + 1}, ${label}`);
      c.setAttribute("aria-selected", String(selection.has(i)));
    }

    boardEl.classList.toggle("solved", solved);
    if (selection.size) boardEl.setAttribute("aria-activedescendant", `sq${cursor}`);
    else boardEl.removeAttribute("aria-activedescendant");

    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = solved;
    notesBtn.classList.toggle("on", noting());
    notesBtn.setAttribute("aria-pressed", String(noting()));
    padEl.classList.toggle("notes", noting());
    digitBtns.forEach((b, k) => {
      b.classList.toggle("done", values.filter((v) => v === k + 1).length >= n);
      b.setAttribute("aria-pressed", String(armed === k + 1));
    });
    screen.classList.toggle("left", options.left);
  }

  function flash(list: Iterable<number>, name: "flash" | "deny") {
    for (const i of list) {
      cells[i].getAnimations().forEach((a) => a.cancel());
      if (name === "flash") {
        cells[i].animate([{ backgroundColor: "var(--dg-flash)" }, {}], { duration: 500, easing: "ease-out" });
      } else if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
        cells[i].animate(
          [{ transform: "none" }, { transform: "translateX(-3px)" }, { transform: "translateX(3px)" }, { transform: "none" }],
          { duration: 180 },
        );
      }
    }
  }

  /* ---------- Messages ---------- */
  /** Drop whatever was being pointed out. */
  function quiet() {
    hint = null;
    wrong = new Set();
    say("");
  }

  /* ---------- Saving ---------- */
  const persist = () => store(spec.saveKey, toB64(game.save()));

  function open(next: G) {
    game?.free();
    game = next;
    if (n !== spec.size(game)) {
      n = spec.size(game);
      build();
    }
    spec.opened?.(game, boardEl);
    givens = game.givens();
    selection.clear();
    armed = 0;
    quiet();
    paint();
    persist();
  }

  function newGame(create = () => spec.create(game)) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game?.canUndo && !game.solved ? game.save() : null;
    open(create());
    if (previous) {
      say(words.started, {
        label: words.back,
        run: () => {
          const old = spec.load(previous);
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
    if (!ok) {
      flash(touched, "deny");
      return false;
    }
    quiet();
    const full = game.values().every((v) => v > 0);
    if (armed && game.values().filter((v) => v === armed).length === n) armed = 0;
    if (game.solved) {
      selection.clear();
      armed = 0;
      // `values` is still the board before this.
      ripple(cells, n, game.values().findIndex((v, i) => v !== values[i]));
      say("Solved!", { label: "New puzzle", run: () => newGame() });
      play("win");
    } else if (full) {
      say(words.full, { label: words.show, run: check });
    }
    paint();
    persist();
    return true;
  }

  function enter(list: number[], d: number, asNote: boolean) {
    if (!changed(asNote ? game.toggleNote(Uint32Array.from(list), d) : game.place(list[0], d, options.tidy), list)) return;
    const [i] = list;
    if (asNote) play("note");
    // Placing the digit that's already there takes it out.
    else if (!values[i]) play("erase");
    // Only if it's marked on the board. Any other mistake is for Check to find.
    else play(clashes.has(i) || spec.broken?.(i) ? "wrong" : "place");
  }

  function digit(d: number, asNote = false) {
    if (game.solved) return;
    if (!selection.size) return arm(d);
    enter([...selection], d, asNote || noting());
  }

  function erase(list: Iterable<number> = selection) {
    const from = Uint32Array.from(list);
    if (from.length && changed(game.erase(from))) play("erase");
  }

  function fillNotes() {
    if (changed(game.fillNotes())) play("note");
  }

  function step(move: () => Uint32Array) {
    const before = values;
    const touched = move();
    if (!touched.length) return;
    changed(true);
    play("undo");
    // Take the selection to where the change happened.
    const filled = [...touched].filter((i) => before[i] !== values[i]);
    const target = filled.length === 1 ? filled : touched.length === 1 ? [...touched] : [];
    if (target.length && !armed && !game.solved) select(target);
    flash(touched, "flash");
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  function toggleNotes() {
    if (selection.size > 1) {
      // Several squares only take notes, so turning notes off goes back to one.
      noteMode = false;
      return select([cursor]);
    }
    noteMode = !noteMode;
    paint();
  }

  /* ---------- Help ---------- */
  function check() {
    if (game.solved) return;
    quiet();
    wrong = new Set(game.mistakes());
    if (!wrong.size) {
      say(words.noMistakes);
    } else {
      const list = [...wrong];
      say(words.mistakes(wrong.size), {
        label: words.clear(wrong.size),
        run: () => erase(list),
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
      const { place } = hint;
      if (changed(game.applyHint(options.tidy))) play(place ? "place" : "note");
      return;
    }
    if (hint) {
      hint.explained = true;
      say(spec.explain(hint, n), { label: hint.place ? `Place ${hint.place}` : "Cross out", run: nextHint }, dismiss);
      if (hint.place) select(hint.cells);
      else select([]);
      return;
    }
    quiet();
    const h = game.hint();
    if (!h) {
      // Nothing sound follows from a wrong digit, so that comes first.
      say(words.stuck, { label: words.show, run: check }, dismiss);
      return paint();
    }
    const set = h.digits;
    hint = {
      technique: h.technique,
      houses: [...h.houses()],
      cells: [...h.cells()],
      digits: digits.filter((d) => has(set, d)),
      place: h.place,
      eliminated: h.eliminated(),
      marks: h.marks(),
      explained: false,
    };
    h.free();
    say(spec.nudge(hint, n), { label: words.show, run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  const DRAG_START = 1 / 3; // of a square, past its edge
  /** Where the pointer is, in squares from the top left one. A gap belongs to the closer square. */
  function spot(e: PointerEvent) {
    const r = boardEl.getBoundingClientRect();
    const across = n + (n - 1) * gap;
    return { x: ((e.clientX - r.left) / r.width) * across, y: ((e.clientY - r.top) / r.height) * across };
  }
  function cellAt(e: PointerEvent) {
    const [x, y] = Object.values(spot(e)).map((v) => Math.floor((v + gap / 2) / (1 + gap)));
    return x >= 0 && x < n && y >= 0 && y < n ? y * n + x : -1;
  }

  /** How far the pointer is outside a square, in squares. */
  function outside(e: PointerEvent, i: number) {
    const at = spot(e);
    const x = at.x - (i % n) * (1 + gap);
    const y = at.y - Math.floor(i / n) * (1 + gap);
    return Math.max(-x, x - 1, -y, y - 1);
  }

  // Clicks on one square go: select it, switch notes on or off, then unselect it with notes off.
  // `again`: the press began on the square already selected.
  // `moved`: the pointer has gone far enough to be a drag, not a tap that slipped over the line.
  let drag: { id: number; last: number; again: boolean; moved: boolean } | null = null;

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
    drag = { id: e.pointerId, last: i, again: !adding && selection.size === 1 && selection.has(i), moved: false };
    if (drag.again) return;
    if (adding && selection.has(i)) select([...selection].filter((c) => c !== i));
    else select(adding ? [...selection, i] : [i]);
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const i = cellAt(e);
    if (i < 0 || i === drag.last) return;
    if (!drag.moved && outside(e, drag.last) < DRAG_START) return;
    drag.moved = true;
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
  for (const el of [$(".topbar"), $(".dg-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-digit]");
    if (spec.clicked?.(target, newGame, game)) return;
    if (!t) {
      if (!target.closest(".dg-board, .dg-panel, .topbar, dialog")) select([]);
      return;
    }
    if (t.dataset.digit) {
      // The click that ends a long press has already done its job.
      if (held && e.detail > 0) held = false;
      else digit(Number(t.dataset.digit), e.shiftKey);
      return;
    }
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "notes": toggleNotes(); break;
      case "hint": nextHint(); break;
      case "check": check(); break;
      case "new": newGame(); break;
      case "erase": erase(); break;
      case "fill": dialog.close(); fillNotes(); break;
      case "restart": dialog.close(); if (changed(game.restart())) play("undo"); break;
    }
  });

  bindOptions(dialog, spec.optionsKey, options, paint);

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function onKey(e: KeyboardEvent) {
    if (screen.querySelector("dialog[open]") || e.altKey) return;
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
      const d = Number(num[2]);
      if (!e.repeat && d <= n) d === 0 ? erase() : digit(d, e.shiftKey);
      return e.preventDefault();
    }
    const arrow = ARROWS[k];
    if (arrow) {
      if (!game.solved) {
        if (selection.size || armed) {
          const x = ((cursor % n) + arrow[0] + n) % n;
          const y = (Math.floor(cursor / n) + arrow[1] + n) % n;
          cursor = y * n + x;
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
      case "a": fillNotes(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        quiet();
        select([]);
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  function restore(): G | undefined {
    try {
      return spec.load(fromB64(localStorage.getItem(spec.saveKey) ?? ""));
    } catch {
      return undefined;
    }
  }
  const saved = restore();
  open(saved && !saved.solved ? saved : spec.create(saved));

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
