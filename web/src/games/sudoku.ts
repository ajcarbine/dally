import "./sudoku.css";
import { list, mountDigits, type Hint } from "../digits";
import { randomSeed, Sudoku } from "../wasm";

const LEVELS = ["Easy", "Medium", "Hard", "Expert"];

const OPTIONS = {
  tidy: { label: "Clear notes a new digit rules out", on: true },
  same: { label: "Highlight matching digits", on: true },
  shade: { label: "Shade the row, column, and box", on: true },
  clashes: { label: "Mark repeated digits", on: true },
  left: { label: "Keypad on the left (wide screens)", on: false },
};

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

const houseName = (h: number) => (h < 9 ? "row" : h < 18 ? "column" : "box");
/** Houses are rows, columns, then boxes. */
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

const create = (level: number) => new Sudoku(level, ...randomSeed());

export const mountSudoku = (root: HTMLElement) =>
  mountDigits<Sudoku>(root, {
    name: "sudoku",
    saveKey: "dally.sudoku.v1",
    optionsKey: "dally.sudoku.options",
    options: OPTIONS,
    keys: KEYS,
    words: {
      title: "Sudoku",
      board: "Sudoku grid",
      pad: "Digits",
      repeated: "repeated",
      misfit: "doesn't fit",
      full: "Every square is filled, but something doesn't fit.",
      noMistakes: "Nothing wrong so far.",
      mistakes: (n) => (n === 1 ? "This digit doesn't fit." : "These digits don't fit."),
      clear: (n) => (n === 1 ? "Clear it" : "Clear them"),
      stuck: "Something already placed doesn't fit.",
      show: "Show me",
      started: "New puzzle started.",
      back: "Go back",
    },
    choices: `
      <div class="segmented" role="group" aria-label="New puzzle by difficulty">
        ${LEVELS.map((l, i) => `<button data-level="${i}" title="New ${l.toLowerCase()} puzzle">${l}</button>`).join("")}
      </div>`,
    size: () => 9,
    load: (data) => Sudoku.load(data),
    create: (like) => create(like?.level ?? 0),
    sees,
    inHouse,
    // One house at most, and none for patterns that span the board.
    look: (hint, i) => hint.technique <= HIDDEN_TRIPLE && inHouse(hint.houses[0], i),
    nudge,
    explain,
    paint: (game) =>
      root.querySelectorAll<HTMLElement>("[data-level]").forEach((b) => b.setAttribute("aria-pressed", String(Number(b.dataset.level) === game.level))),
    clicked(target, start) {
      const level = target.closest<HTMLElement>("[data-level]")?.dataset.level;
      if (level) start(() => create(Number(level)));
      return level !== undefined;
    },
  });
