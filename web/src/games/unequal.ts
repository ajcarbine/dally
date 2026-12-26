import "./unequal.css";
import { list, mountDigits, type Hint } from "../digits";
import { icons } from "../icons";
import { randomSeed, Unequal } from "../wasm";

const SIZES = [4, 5, 6, 7];
const MODES = ["Unequal", "Adjacent"]; // codes from the Rust core
const LEVELS = ["Easy", "Medium", "Hard"]; // these too

const OPTIONS = {
  tidy: { label: "Clear notes a new number rules out", on: true },
  same: { label: "Highlight matching numbers", on: true },
  shade: { label: "Shade the row and column", on: true },
  clashes: { label: "Mark broken rules", on: true },
  left: { label: "Keypad on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move (Shift selects more)"],
  ["1–7", "Fill in (Shift for a note)"],
  ["Space", "Notes on or off"],
  ["Backspace", "Erase"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["A", "Fill in all notes"],
  ["N", "New puzzle"],
];

// Technique codes from the Rust core.
const HIDDEN_SINGLE = 0, NAKED_SINGLE = 1, RUN = 2, BAR = 3, BETWEEN = 4, STRAIGHT = 5, APART = 6;
const NAKED_PAIR = 7, HIDDEN_PAIR = 8, NAKED_TRIPLE = 9, HIDDEN_TRIPLE = 10, X_WING = 11, XY_WING = 12;

/** Space for a sign, as a share of a square. */
const GAP = 0.4;

/** A "less than" sign, centered on 0, 0. Its narrow end points at the lower number. */
export const chevron = "M4-8L-4 0 4 8";
/** A bar, for numbers one apart, and the hollow one that points out a gap without. */
const bar = "M-2-8.5h4v17h-4z", noBar = "M-3.5-8h7v16h-7z";

const sees = (a: number, b: number, n: number) => Math.floor(a / n) === Math.floor(b / n) || a % n === b % n;
/** Rows, then columns. */
const inHouse = (h: number, i: number, n: number) => (h < n ? Math.floor(i / n) === h : i % n === h - n);

export function mountUnequal(root: HTMLElement): () => void {
  /** The lower square, then the higher. In Adjacent, every gap, in reading order, with a bar or not. */
  let signs: [number, number][] = [];
  let bars: boolean[] = []; // none in Unequal
  let marks: HTMLElement[] = [];
  let broken = new Set<number>();
  const isLower = (a: number, b: number) => signs.some(([low, high]) => low === a && high === b);

  /* ---------- Hint wording ---------- */
  const lineName = (h: Hint, n: number) => (h.houses[0] < n ? "row" : "column");
  const usesSigns = (h: Hint) => h.technique >= RUN && h.technique <= APART;

  /** What to look for. The board shows where. */
  function nudge(h: Hint, n: number): string {
    const line = lineName(h, n), d = list(h.digits);
    switch (h.technique) {
      case HIDDEN_SINGLE: return `A number with one place left in this ${line}`;
      case NAKED_SINGLE: return "A square with one number left";
      case RUN: return h.cells.length === 2 ? "What this sign rules out" : `A run of ${h.cells.length - 1} signs`;
      case BAR: return "What this bar rules out";
      case BETWEEN: return isLower(h.cells[0], h.cells[1]) ? "Lower than two squares" : "Higher than two squares";
      case STRAIGHT: return `${h.cells.length - 1} bars in a line`;
      case APART: return "What having no bar rules out";
      case NAKED_PAIR: return `A naked pair in this ${line}`;
      case HIDDEN_PAIR: return `A hidden pair in this ${line}`;
      case NAKED_TRIPLE: return `A naked triple in this ${line}`;
      case HIDDEN_TRIPLE: return `A hidden triple in this ${line}`;
      case X_WING: return `An X-wing on ${d}`;
      case XY_WING: return `An XY-wing that rules out a ${d}`;
      default: return `A swordfish on ${d}`;
    }
  }

  function explain(h: Hint, n: number): string {
    const line = lineName(h, n), d = list(h.digits), limit = h.digits[0];
    const either = d.replace(" and ", " or ");
    switch (h.technique) {
      case HIDDEN_SINGLE: return `${d} has nowhere else to go in this ${line}`;
      case NAKED_SINGLE: return `Only ${d} is left for this square`;
      case RUN: {
        // The last square limits the rest, one more for each sign on the way to the first.
        const steps = h.cells.length - 1;
        const away = steps === 1 ? "" : `, ${steps} signs away,`;
        return isLower(h.cells[0], h.cells[1])
          ? `The high end is ${limit} at most, so the low end${away} is ${limit - steps} at most`
          : `The low end is ${limit} at least, so the high end${away} is ${limit + steps} at least`;
      }
      case BETWEEN:
        return isLower(h.cells[0], h.cells[1])
          ? `The two higher squares differ, so one is ${limit + 1} at most, and this is ${limit} at most`
          : `The two lower squares differ, so one is ${limit - 1} at least, and this is ${limit} at least`;
      case BAR: return `Nothing left across the bar is one away from ${either}`;
      case STRAIGHT:
        return `Nothing repeats in a ${line}, so these go straight up or straight down, and what's crossed out fits neither way`;
      case APART: return `With no bar, these are more than 1 apart, and everything left on the other side is too close to ${either}`;
      case NAKED_PAIR:
      case NAKED_TRIPLE: return `These squares take ${d} between them, so the rest of the ${line} can't`;
      case HIDDEN_PAIR:
      case HIDDEN_TRIPLE: return `In this ${line}, ${d} only fit in these squares, so nothing else goes there`;
      case XY_WING: return `One of these squares has to be ${d}, so a square in line with both ends can't be`;
      default: {
        const cross = line === "row" ? "columns" : "rows";
        return `These ${line}s put ${d} in the same ${h.technique === X_WING ? "two" : "three"} ${cross}, so it's out of the rest of those ${cross}`;
      }
    }
  }

  /* ---------- Signs ---------- */
  function drawSigns(game: Unequal, board: HTMLElement) {
    const n = game.size;
    const adjacent = game.mode === 1;
    const flat = adjacent ? game.gaps() : game.signs();
    const each = adjacent ? 3 : 2;
    signs = Array.from({ length: flat.length / each }, (_, k) => [flat[k * each], flat[k * each + 1]]);
    bars = adjacent ? signs.map((_, k) => flat[k * each + 2] === 1) : [];
    for (const m of marks) m.remove();
    marks = signs.map(([low, high], k) => {
      const first = Math.min(low, high);
      const across = Math.abs(low - high) === 1;
      const m = document.createElement("span");
      m.setAttribute("aria-hidden", "true");
      m.style.gridArea = `${Math.floor(first / n) + 1} / ${(first % n) + 1}`;
      const turn = (across ? 0 : 90) + (low === first ? 0 : 180);
      m.innerHTML = `<svg viewBox="-12 -12 24 24"><path transform="rotate(${turn})" d="${!adjacent ? chevron : bars[k] ? bar : noBar}"/></svg>`;
      m.dataset.way = across ? "across" : "down";
      if (adjacent) m.dataset.bar = String(bars[k]);
      return m;
    });
    board.append(...marks);
    board.setAttribute("aria-label", `Unequal board${adjacent ? ", adjacent" : ""}`);

    root.querySelector(".uq-kind")!.innerHTML = `<span>${n}×${n} ${LEVELS[game.level]}</span>${icons.back}`;
  }

  function paintSigns(game: Unequal, hint: Hint | null, mark: boolean) {
    broken = new Set(mark ? game.broken() : []);
    // Signs that lead from each square to the next, except that a square between two meets them both.
    const joined = hint && usesSigns(hint) ? hint.cells : [];
    const touches = ([low, high]: [number, number]) => {
      const [a, b] = [joined.indexOf(low), joined.indexOf(high)].sort((x, y) => x - y);
      return a >= 0 && (hint!.technique === BETWEEN ? a === 0 : b === a + 1);
    };
    marks.forEach((m, k) => (m.className = `uq-sign${broken.has(k) ? " broken" : ""}${touches(signs[k]) ? " key" : ""}`));
  }

  function about(i: number): string {
    const says = signs.flatMap(([low, high], k) => {
      // A gap with no bar goes without saying, unless that's the trouble.
      if ((i !== low && i !== high) || (bars[k] === false && !broken.has(k))) return [];
      const other = i === low ? high : low;
      const side = other === i + 1 ? "right" : other === i - 1 ? "left" : other > i ? "below" : "above";
      const says = bars.length ? (bars[k] ? "bar" : "no bar") : i === low ? "lower than" : "higher than";
      return `, ${says} ${side}${broken.has(k) ? " (broken)" : ""}`;
    });
    return says.join("");
  }

  /* ---------- New puzzle ---------- */
  const create = (mode: number, size: number, level: number) => new Unequal(size, mode, level, ...randomSeed());
  const pick = { mode: 0, size: 0, level: 0 };
  const PICKS = Object.keys(pick) as (keyof typeof pick)[];
  const newDialog = () => root.querySelector<HTMLDialogElement>(".uq-new")!;

  function paintPick() {
    for (const name of PICKS) {
      root.querySelectorAll(`[data-pick-${name}]`).forEach((b, k) => b.setAttribute("aria-pressed", String(k === pick[name])));
    }
  }

  const choices = (name: string, label: string, texts: string[]) =>
    `<div class="segmented" role="group" aria-label="${label}">${texts.map((t, k) => `<button data-pick-${name}="${k}">${t}</button>`).join("")}</div>`;

  return mountDigits<Unequal>(root, {
    name: "unequal",
    saveKey: "dally.unequal",
    optionsKey: "dally.unequal.options",
    options: OPTIONS,
    keys: KEYS,
    words: {
      title: "Unequal",
      board: "Unequal board",
      pad: "Numbers",
      repeated: "repeated",
      misfit: "wrong",
      full: "A number doesn't fit",
      noMistakes: "No mistakes",
      mistakes: (n) => (n === 1 ? "1 wrong number" : `${n} wrong numbers`),
      clear: () => "Clear",
      stuck: "Wrong number on the board",
      show: "Show",
      started: "New puzzle",
      back: "Restore last puzzle",
    },
    choices: `<button class="btn uq-kind" aria-haspopup="dialog" title="Mode, size, and level"></button>`,
    dialogs: `
      <dialog class="options uq-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          ${choices("mode", "Mode", MODES)}
          ${choices("size", "Size", SIZES.map((n) => `${n}×${n}`))}
          ${choices("level", "Level", LEVELS)}
          <button class="btn primary uq-start">Start</button>
        </div>
      </dialog>`,
    size: (game) => game.size,
    gap: GAP,
    load: (data) => Unequal.load(data),
    create: (like) => create(like?.mode ?? 0, like?.size ?? 5, like?.level ?? 0),
    sees,
    inHouse,
    // The squares the signs join, or the one line it's about. None for patterns that span the board.
    look: (hint, i, n) =>
      usesSigns(hint) ? hint.cells.includes(i) : hint.technique <= HIDDEN_TRIPLE && inHouse(hint.houses[0], i, n),
    nudge,
    explain,
    opened: drawSigns,
    paint: (game, hint, options) => paintSigns(game, hint, options.clashes),
    broken: (i) => signs.some((ends, k) => broken.has(k) && ends.includes(i)),
    about,
    clicked(target, start, game) {
      const b = target.closest<HTMLElement>(".uq-kind, .uq-new button:not([data-act])");
      if (!b) return false;
      if (b.classList.contains("uq-kind")) {
        pick.mode = game.mode;
        pick.size = SIZES.indexOf(game.size);
        pick.level = game.level;
        paintPick();
        newDialog().showModal();
      } else if (b.classList.contains("uq-start")) {
        newDialog().close();
        start(() => create(pick.mode, SIZES[pick.size], pick.level));
      } else {
        const { pickMode, pickSize, pickLevel } = b.dataset;
        if (pickMode) pick.mode = Number(pickMode);
        if (pickSize) pick.size = Number(pickSize);
        if (pickLevel) pick.level = Number(pickLevel);
        paintPick();
      }
      return true;
    },
  });
}
