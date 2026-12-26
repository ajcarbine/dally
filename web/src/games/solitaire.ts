import "./solitaire.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { cardElement, short, spoken, suitOf } from "../cards";
import { icons, suits } from "../icons";
import { play as playSound, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Solitaire } from "../wasm";
import { pictures } from "./solitaire-pictures";

// No timer, score, move count, or record of wins: only the games in play are saved.

type Family = keyof typeof pictures;
// Kinds are from the Rust core. Klondike is also 1, when it draws three. Spider is also 8 and
// 9, with two suits and four.
const FAMILIES: Record<Family, { name: string; kind: number }> = {
  klondike: { name: "Klondike", kind: 0 },
  freecell: { name: "FreeCell", kind: 2 },
  yukon: { name: "Yukon", kind: 3 },
  golf: { name: "Golf", kind: 4 },
  tripeaks: { name: "TriPeaks", kind: 5 },
  pyramid: { name: "Pyramid", kind: 6 },
  spider: { name: "Spider", kind: 7 },
};
/** How many suits Spider can have, in the order of its kinds. */
const SUITS = [1, 2, 4];
const SUIT_WORDS = ["one suit", "two suits", "four suits"];
const isFamily = (f: string | null): f is Family => f !== null && Object.hasOwn(FAMILIES, f);

/** In some games, cards are dealt to a spread and cleared from it. Rows and columns are in cards. */
interface Spread {
  rows: number;
  columns: number;
  /** Space between columns, and the least and most of each row that shows, as shares of a card. */
  gap: number;
  fan: [number, number];
  /** The row and column of each card, by row. */
  spots: [number, number][];
  /** Which column the stock is in, and so on. */
  below: Record<number, number>;
}
const rowsOf = (...rows: number[][]) => rows.flatMap((row, r) => row.map((x): [number, number] => [r, x]));
const upTo = (n: number, from = 0) => Array.from({ length: n }, (_, i) => from + i);

const saveKey = (f: Family) => `dally.solitaire.${f}`;
const LAST_KEY = "dally.solitaire.last";
const OPTIONS_KEY = "dally.solitaire.options";
const SUITS_KEY = "dally.solitaire.suits";

const OPTIONS = {
  three: { label: "Draw three in Klondike", on: false },
  right: { label: "Stock on the right", on: false },
};

const KEYS = [
  ["Arrows", "Move (up and down pick how many)"],
  ["Space", "Pick up, put down, or draw"],
  ["Enter", "Send to the best place"],
  ["D", "Draw"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New deal"],
];

// Places from the Rust core. Columns start at 0. Spider's ten run past the start of the cells,
// which it doesn't have, and all its finished runs go to the first foundation.
const CELLS = 8, FOUNDATIONS = 12, WASTE = 16, STOCK = 17, AWAY = 18, SPOTS = 20;
const PLACES = SPOTS + 35;
const isFoundation = (p: number) => p >= FOUNDATIONS && p < WASTE;
/** A place in a spread, for one card. */
const isSpot = (p: number) => p >= SPOTS;

const SPREADS: Partial<Record<Family, Spread>> = {
  golf: {
    rows: 5, columns: 7, gap: 0.12, fan: [0.3, 0.5],
    spots: rowsOf(...upTo(5).map(() => upTo(7))),
    below: { [STOCK]: 0, [WASTE]: 3 },
  },
  tripeaks: {
    rows: 4, columns: 10, gap: 0.05, fan: [0.42, 0.62],
    spots: rowsOf([1.5, 4.5, 7.5], [1, 2, 4, 5, 7, 8], upTo(9, 0.5), upTo(10)),
    below: { [STOCK]: 0, [WASTE]: 4.5 },
  },
  pyramid: {
    rows: 7, columns: 7, gap: 0.12, fan: [0.36, 0.56],
    spots: rowsOf(...upTo(7).map((r) => upTo(r + 1, 3 - r / 2))),
    below: { [STOCK]: 0, [WASTE]: 1, [AWAY]: 6 },
  },
};

const DRAG_PX = 6;
const MOVE_MS = 240;

/** The last `count` cards of a place. */
interface Grip {
  from: number;
  count: number;
}

export function mountSolitaire(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string, cls = "") =>
    `<button class="btn ${cls}" data-act="${act}" title="${label} (${key})" aria-label="${label}">${icon}<span class="label">${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game solitaire">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Solitaire</h1>
        <button class="btn so-pick" data-act="pick" aria-haspopup="dialog" title="Change game"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="so-table" role="application" tabindex="0"></div>
      <div class="sr-only" aria-live="polite"></div>
      ${messageHtml}
      <div class="toolbar">
        ${tool("undo", icons.undo, "Undo", "U")}
        ${tool("redo", icons.redo, "Redo", "R")}
        ${tool("hint", icons.hint, "Hint", "H")}
        ${tool("new", icons.refresh, "New deal", "N", "primary")}
      </div>
      ${optionsHtml(
        OPTIONS,
        `<button class="btn" data-act="restart">Start over</button>`,
        KEYS,
        `<div class="so-suits"><span>Suits in Spider</span><div class="segmented" role="group" aria-label="Suits in Spider">
          ${SUITS.map((n, i) => `<button data-suits="${i}">${n}</button>`).join("")}
        </div></div>`,
      )}
      <dialog class="options so-games" aria-label="Solitaire">
        <div class="options-sheet">
          <header><h2>Solitaire</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="so-kinds" role="group" aria-label="Game">
            ${Object.entries(FAMILIES).map(([f, { name }]) => `<button data-family="${f}">${pictures[f as Family]}<span>${name}</span></button>`).join("")}
          </div>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".solitaire");
  const tableEl = $(".so-table");
  const spokenEl = $(".sr-only");
  const say = messageStrip(root);
  const dialog = $<HTMLDialogElement>(".options:not(.so-games)");
  const picker = $<HTMLDialogElement>(".so-games");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn] = ["undo", "redo", "hint"].map(button);
  const pickBtn = button("pick");
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  /** Which of `SUITS` the next Spider deal has. */
  let suitChoice = 0;
  try {
    const saved = Number(localStorage.getItem(SUITS_KEY));
    if (saved in SUITS) suitChoice = saved;
  } catch {
    // Blocked storage: start with one.
  }
  let family: Family = "klondike";
  let game!: Solitaire;

  /* ---------- Table ---------- */
  let cards: HTMLElement[] = [];
  const slots = Array.from({ length: AWAY + 1 }, (_, p) => {
    const el = document.createElement("div");
    el.className = "so-slot";
    el.dataset.place = String(p);
    if (isFoundation(p)) el.innerHTML = suits[p - FOUNDATIONS];
    if (p === STOCK) el.innerHTML = icons.refresh;
    return el;
  });
  /** How many suits the cards have, going round again after the last. */
  let suitCount = 0;
  /** What a card shows. Spider has more than one of each. */
  const face = (c: number) => (Math.floor(c / 13) % suitCount) * 13 + (c % 13);

  /** Get out the cards that this game is played with. */
  function unpack() {
    const spider = game.kind >= FAMILIES.spider.kind;
    const count = spider ? 104 : 52, suitsNow = spider ? SUITS[game.kind - FAMILIES.spider.kind] : 4;
    if (cards.length === count && suitCount === suitsNow) return;
    suitCount = suitsNow;
    cards = Array.from({ length: count }, (_, c) => {
      const el = cardElement(face(c));
      el.dataset.card = String(c);
      return el;
    });
    where = new Uint8Array(count * 3);
    tableEl.replaceChildren(...slots, ...cards);
  }

  /** The cards in each place, bottom first. */
  let piles: number[][] = Array.from({ length: PLACES }, () => []);
  let where: Uint8Array = new Uint8Array();
  const placeOf = (c: number) => where[c * 3];
  const indexOf = (c: number) => where[c * 3 + 1];
  const faceUp = (c: number) => where[c * 3 + 2] === 1;

  // Measurements, in pixels.
  let w = 0, h = 0, gap = 0, left = 0, rowGap = 0;
  /** Small cards have larger numbers for their size, so more of each card has to show. */
  const small = () => w < 60;
  const spread = () => SPREADS[family];
  const columns = () => spread()?.columns ?? (family === "spider" ? 10 : family === "freecell" ? 8 : 7);
  const isColumn = (p: number) => p < columns();
  /** In a wide, short window, Spider's stock and finished runs go beside the columns, not above. */
  let beside = false;
  // For spreads: where the first row starts, how far apart rows are, and where the stock's row is.
  let top = 0, rowStep = 0, below = 0;

  /** Places along the top, left to right. Null is a space, which the waste fans into in Klondike. */
  function topRow(): (number | null)[] {
    const up = [12, 13, 14, 15];
    if (family === "freecell") return [8, 9, 10, 11, ...up];
    if (family === "yukon") return [null, null, null, ...up];
    if (family === "spider") {
      const row = [STOCK, ...upTo(8).map(() => null), FOUNDATIONS];
      return options.right ? row.reverse() : row;
    }
    return options.right ? [...up, null, WASTE, STOCK] : [STOCK, WASTE, null, ...up];
  }

  function fit() {
    if (!game) return;
    const W = tableEl.clientWidth, H = tableEl.clientHeight;
    beside = family === "spider" && W > 2 * H;
    const n = columns() + (beside ? 2 : 0);
    const s = spread();
    // Wide enough to fill the row, but leaving room for long columns, or for every row of a spread.
    // Spider's columns are the longest.
    const least = s ? 1.42 * (2.2 + (s.rows - 1) * s.fan[0]) : beside ? 5.8 : family === "spider" ? 8.4 : 6.8;
    w = Math.floor(Math.min(112, W / (n + (n - 1) * (s?.gap ?? (n > 8 ? 0.05 : 0.12))), H / least));
    // With this many across, a phone's cards are narrow. Being taller makes them easier to tap.
    const slim = (s !== undefined || family === "spider") && w < 44;
    h = Math.round(w * (slim ? Math.min(1.75, H / least / w * 1.42) : 1.42));
    gap = Math.min(w * (s ? s.gap * 1.5 : 0.3), (W - n * w) / (n - 1));
    rowGap = Math.round(h * 0.2);
    left = (W - n * w - (n - 1) * gap) / 2;
    if (s) {
      const [min, max] = s.fan;
      rowStep = h * Math.max(min, Math.min(max, (H / h - 2.2) / (s.rows - 1)));
      const height = (s.rows - 1) * rowStep + 2 * h + rowGap;
      top = Math.max(0, (H - height) / 2);
      below = top + height - h;
    }
    tableEl.style.setProperty("--w", `${w}px`);
    tableEl.style.setProperty("--h", `${h}px`);
    tableEl.classList.toggle("slim", slim);
    tableEl.classList.toggle("beside", beside);
    tableEl.dataset.game = family;
    const shown = new Set(s ? Object.keys(s.below).map(Number) : [...upTo(columns()), ...topRow()]);
    slots.forEach((slot, p) => {
      slot.hidden = !shown.has(p);
      if (slot.hidden) return;
      const { x, y } = origin(p);
      slot.style.transform = `translate(${x}px, ${y}px)`;
    });
    paint(false);
  }

  function origin(p: number) {
    const s = spread();
    if (s) {
      const [row, column] = isSpot(p) ? s.spots[p - SPOTS] : [0, options.right ? s.columns - 1 - s.below[p] : s.below[p]];
      return { x: left + column * (w + gap), y: isSpot(p) ? top + row * rowStep : below };
    }
    if (beside) {
      const at = isColumn(p) ? p + 1 : (p === STOCK) === options.right ? columns() + 1 : 0;
      return { x: left + at * (w + gap), y: 0 };
    }
    const at = isColumn(p) ? p : topRow().indexOf(p);
    return { x: left + at * (w + gap), y: isColumn(p) ? h + rowGap : 0 };
  }

  /** In Golf and TriPeaks, cards are played to the waste, and there's one trip through the stock. */
  const once = () => family === "golf" || family === "tripeaks";

  /** Where a card sits, counting `i` from the bottom of its pile. */
  function spot(p: number, i: number) {
    const { x, y } = origin(p);
    const pile = piles[p];
    if (once()) {
      // The stock only goes round once, so show how much is left. The pile is all in one spot.
      const away = Math.min(w * 0.13, (Math.abs(origin(WASTE).x - x) - w * 1.3) / 22);
      return { x: p === STOCK ? x + (options.right ? -i : i) * away : x, y };
    }
    if (p === WASTE) {
      // Only the last three show, each with its corner clear of the next.
      const last = Math.min(2, pile.length - 1);
      const at = Math.max(0, last - (pile.length - 1 - i));
      return { x: x + (options.right ? at - last : at) * w * (small() ? 0.56 : 0.42), y };
    }
    if (family === "spider" && !isColumn(p)) {
      // How many deals are left, and the king of each finished run, fanned toward the middle.
      const [size, step] = p === STOCK ? [10, 0.2] : [13, 0.62];
      if (beside) return { x, y: y + (Math.floor(i / size) * (tableEl.clientHeight - h)) / 7 };
      return { x: x + (origin(p).x > tableEl.clientWidth / 2 ? -1 : 1) * Math.floor(i / size) * step * w, y };
    }
    if (!isColumn(p)) return { x, y };
    const down = pile.filter((c) => !faceUp(c)).length;
    const room = tableEl.clientHeight - y - h;
    // Spread out where there's height to spare, as on a phone held upright.
    const fan = Math.min(h * (small() ? 0.5 : 0.42), Math.max(h * 0.31, room / 13));
    const offset = (k: number) => Math.min(k, down) * h * 0.13 + Math.max(0, k - down) * fan;
    const squeeze = Math.min(1, room / Math.max(1, offset(pile.length - 1)));
    return { x, y: y + offset(i) * squeeze };
  }

  let settle: number | undefined;
  /** Later cards in a pile, or in a spread, lie over the ones before. */
  const layer = (c: number) => (isSpot(placeOf(c)) ? placeOf(c) - SPOTS : indexOf(c)) + 1;

  /** Put every card where it belongs. Cards that change place slide over the rest. */
  function paint(animate = true) {
    const before = where;
    where = game.layout();
    piles = Array.from({ length: PLACES }, () => []);
    for (let c = 0; c < cards.length; c++) piles[placeOf(c)][indexOf(c)] = c;

    tableEl.classList.toggle("still", !animate);
    for (let c = 0; c < cards.length; c++) {
      const el = cards[c], p = placeOf(c), i = indexOf(c);
      const { x, y } = spot(p, i);
      el.style.transform = `translate(${x}px, ${y}px)`;
      const moved = animate && before[c * 3] !== p;
      el.style.zIndex = String(layer(c) + (moved ? 200 : 0));
      el.classList.toggle("down", !faceUp(c));
      el.classList.toggle("under", !isColumn(p) && i < piles[p].length - 3);
      // In Golf's columns it's plain which cards are covered.
      el.classList.toggle("covered", isSpot(p) && family !== "golf" && !game.free(p));
      if (animate && before[c * 3 + 2] !== where[c * 3 + 2] && !still.matches) {
        el.firstElementChild!.animate([{ transform: "scaleX(0)" }, { transform: "none" }], { duration: 180, easing: "ease-out" });
      }
    }
    clearTimeout(settle);
    settle = window.setTimeout(() => cards.forEach((el, c) => (el.style.zIndex = String(layer(c)))), MOVE_MS);
    mark();

    tableEl.setAttribute("aria-label", `${FAMILIES[family].name} table`);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = game.won;
  }

  /* ---------- Marks: the keyboard cursor, held cards, and the hint ---------- */
  let cursor: Grip | null = null; // only while the keyboard is in use
  let held: Grip | null = null; // picked up with the keyboard
  let hint: { from: number; to: number; count: number } | null = null;
  let over = -1; // the place a dragged card would drop

  const gripped = ({ from, count }: Grip) => (count ? piles[from].slice(-count) : []);
  /** The top card of a place, or its slot. A spot that's been cleared has neither. */
  const ends = (p: number): HTMLElement | undefined => cards[piles[p].at(-1) ?? -1] ?? slots[p];

  function mark() {
    for (const el of [...cards, ...slots]) el.classList.remove("cursor", "held", "hint", "drop");
    if (hint) {
      const els = hint.from === STOCK ? [ends(STOCK)] : [...gripped(hint).map((c) => cards[c]), ends(hint.to)];
      els.forEach((el) => el?.classList.add("hint"));
    }
    if (held) gripped(held).forEach((c) => cards[c].classList.add("held"));
    if (over >= 0) ends(over)?.classList.add("drop");
    if (cursor) {
      const on = held ? [] : gripped(cursor);
      (on.length ? on.map((c) => cards[c]) : [ends(cursor.from)]).forEach((el) => el?.classList.add("cursor"));
    }
  }

  function deny(list: number[]) {
    if (still.matches) return;
    for (const c of list) {
      cards[c].firstElementChild!.animate(
        [{ transform: "none" }, { transform: "translateX(-4px)" }, { transform: "translateX(4px)" }, { transform: "none" }],
        { duration: 180 },
      );
    }
  }

  /* ---------- Saving ---------- */
  const persist = () => store(saveKey(family), toB64(game.save()));

  function saved(f: Family): Solitaire | undefined {
    try {
      return Solitaire.load(fromB64(localStorage.getItem(saveKey(f)) ?? ""));
    } catch {
      return undefined;
    }
  }

  const deal = (f: Family) =>
    new Solitaire(FAMILIES[f].kind + (f === "klondike" ? Number(options.three) : f === "spider" ? suitChoice : 0), ...randomSeed());

  function pick() {
    picker.querySelectorAll<HTMLElement>("[data-family]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.family === family)));
    picker.showModal();
    picker.querySelector<HTMLElement>(`[data-family="${family}"]`)!.focus();
  }

  function open(next: Solitaire) {
    stopAuto();
    game?.free();
    game = next;
    cursor = held = hint = null;
    unpack();
    fit();
    comment();
    persist();
  }

  function redeal() {
    open(deal(family));
    playSound("deal");
  }

  function newGame() {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.won ? game.save() : null;
    redeal();
    if (!previous) return;
    say("New game dealt.", {
      label: "Go back",
      run: () => {
        const old = Solitaire.load(previous);
        if (old) open(old);
      },
    });
  }

  /** Each game keeps its own place, so switching loses nothing. */
  function play(f: Family) {
    family = f;
    store(LAST_KEY, f);
    pickBtn.innerHTML = `${pictures[f]}<span>${FAMILIES[f].name}</span>${icons.back}`;
    const old = saved(f);
    if (old && !old.won) return open(old);
    old?.free();
    open(deal(f));
    playSound("deal");
  }

  /* ---------- Moves ---------- */
  function comment() {
    if (auto !== undefined) say("");
    else if (game.won) say("You won!", { label: "New deal", run: newGame });
    else if (game.finishable) say("", { label: "Finish", run: finish });
    else if (game.stuck) say("No moves left.", { label: "Go back", run: rewind });
    else say("");
  }

  function changed(ok: boolean, sound: Sound = "card") {
    if (!ok) return false;
    playSound(sound);
    held = hint = null;
    if (cursor) cursor.count = 1;
    paint();
    if (cursor && isSpot(cursor.from) && !game.free(cursor.from)) {
      // Its card has gone, or is covered again.
      const from = closest(cursor.from, reachable());
      cursor = from === undefined ? null : { from, count: 1 };
      mark();
    }
    comment();
    persist();
    if (game.won) celebrate();
    return true;
  }

  function draw() {
    // Keep a card picked while looking through the stock for its match.
    const picked = held && isSpot(held.from) ? held : null;
    const ok = changed(game.draw(), family === "spider" ? "deal" : "card"); // ten at once
    if (ok && picked) {
      held = picked;
      mark();
    }
    if (!ok && family === "spider" && piles[STOCK].length) say("Fill the empty columns before dealing.");
    return ok;
  }
  const undo = () => changed(game.undo(), "undo");
  const redo = () => changed(game.redo(), "undo");

  /** Send cards wherever makes most sense. */
  function send({ from, count }: Grip) {
    const to = game.best(from, count);
    if (to < 0) deny(gripped({ from, count }));
    return to >= 0 && changed(game.move(from, to, count));
  }

  /** In Pyramid, pick a card, then the one to take away with it. */
  function pair(grip: Grip) {
    if (!movable(grip).length) return deny(gripped(grip));
    if (game.best(grip.from, 1) === AWAY) return void send(grip);
    if (held && changed(game.move(held.from, grip.from, 1))) return;
    held = held?.from === grip.from ? null : grip;
    mark();
  }
  const act = (grip: Grip) => (family === "pyramid" ? pair(grip) : void send(grip));

  function celebrate() {
    playSound("win");
    stopAuto();
    comment();
    if (still.matches) return;
    // The top card of each pile, which is the kings if there are foundations.
    const tops = piles.flatMap((pile, p) => (p === STOCK ? [] : family === "spider" ? pile.filter((_, i) => i % 13 === 12) : pile.slice(-1)));
    tops.forEach((c, i) => {
      cards[c].firstElementChild!.animate(
        [{ transform: "none" }, { transform: "translateY(-18%) rotate(-4deg)" }, { transform: "none" }],
        { duration: 600, delay: MOVE_MS + i * 90, easing: "ease-in-out" },
      );
    });
  }

  /* ---------- Moves that play themselves ---------- */
  let auto: number | undefined;

  function stopAuto() {
    clearInterval(auto);
    auto = undefined;
  }

  /** Repeat `step` until it returns false or the player does something. */
  function repeat(step: () => boolean, done: () => void) {
    stopAuto();
    const tick = () => {
      if (step()) return;
      stopAuto();
      done();
    };
    auto = window.setInterval(tick, 110);
    tick();
  }

  const finish = () => repeat(() => !game.won && changed(game.finishStep()), comment);

  /* ---------- Help ---------- */
  function rewind() {
    if (changed(game.rewind(), "undo")) say("You can still win from here.");
  }

  /** Back to how things were before asking. */
  const dismiss = {
    label: "Dismiss hint",
    dismiss: true,
    run: () => {
      hint = null;
      mark();
      comment();
    },
  };

  function takeHint() {
    if (!hint) return;
    const { from, to, count } = hint;
    if (from !== STOCK) return void changed(game.move(from, to, count));
    // Draw as far as the card that's wanted, then point it out.
    repeat(() => game.hint()?.[0] === STOCK && draw(), nextHint);
  }

  function nextHint() {
    if (game.won) return;
    if (hint) return takeHint();
    const next = game.hint();
    if (!next) return say("Can't find a way to win from here.", { label: "Go back", run: rewind }, dismiss);
    const [from, to, count] = next;
    hint = { from, to, count };
    held = null;
    mark();
    if (from === STOCK && family === "spider") return say("Deal the next ten cards.", { label: "Do it", run: takeHint }, dismiss);
    if (from === STOCK) return say("The next move is in the stock.", { label: "Draw", run: takeHint }, dismiss);
    const card = gripped(hint)[0];
    const what = `the ${short(face(card))}${count > 1 ? " and the cards on it" : ""}`;
    const onto = piles[to].at(-1);
    say(
      to === AWAY ? `Take away ${what}.`
      : isSpot(from) ? (once() ? `Play ${what}.` : `Take away ${what} and the ${short(face(onto!))}.`)
      : isFoundation(to) ? `Put ${what} up.`
      : to >= CELLS ? `Move ${what} to a free cell.`
      : onto === undefined ? `Move ${what} to the empty column.`
      : `Move ${what} onto the ${short(face(onto))}.`,
      { label: "Do it", run: takeHint },
      dismiss,
    );
  }

  /* ---------- Pointer ---------- */
  /** What's under the pointer, and which cards a press there would take. */
  function gripAt(e: PointerEvent): Grip | null {
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-card], [data-place]");
    if (!el) return null;
    if (el.dataset.place) return { from: Number(el.dataset.place), count: 0 };
    const c = Number(el.dataset.card), from = placeOf(c);
    return { from, count: isColumn(from) ? piles[from].length - indexOf(c) : 1 };
  }

  // `cards` are the ones that can be dragged, with where each started.
  let press: { id: number; x: number; y: number; grip: Grip; cards: { el: HTMLElement; x: number; y: number }[]; dragging: boolean } | null = null;
  let lastTap = { time: 0, x: 0, y: 0 };

  /** Cards that could legally be picked up together. */
  function movable({ from, count }: Grip) {
    const list = gripped({ from, count });
    if (from === STOCK || !list.every(faceUp)) return [];
    if (spread()) return game.free(from) ? list : [];
    if (family === "yukon") return list;
    if (family === "spider" && !isColumn(from)) return [];
    const follows = (a: number, b: number) => (family === "spider" ? a === b : a % 2 !== b % 2);
    const runs = list.every((c, i) => !i || (c % 13 === (list[i - 1] % 13) - 1 && follows(suitOf(face(c)), suitOf(face(list[i - 1])))));
    return runs ? list : [];
  }

  function dropPlace(grip: Grip, x: number, y: number) {
    let best = -1, most = 0;
    for (const to of game.targets(grip.from, grip.count)) {
      // Any foundation will do; the card goes to its own suit's.
      for (const p of isFoundation(to) ? [12, 13, 14, 15] : [to]) {
        const o = origin(p);
        const bottom = (piles[p].length ? spot(p, piles[p].length - 1).y : o.y) + h * 1.3;
        const area = Math.max(0, Math.min(x, o.x) + w - Math.max(x, o.x)) * Math.max(0, Math.min(y + h, bottom) - Math.max(y, o.y));
        if (area > most) [best, most] = [to, area];
      }
    }
    return best;
  }

  tableEl.addEventListener("pointerdown", (e) => {
    const running = auto !== undefined;
    stopAuto();
    if (running) comment();
    if (e.button !== 0 || !e.isPrimary || press) return;
    const grip = gripAt(e);
    cursor = null;
    // A card picked in Pyramid is waiting for its match.
    if (!grip || family !== "pyramid") held = null;
    mark();
    if (!grip || running) return;
    tableEl.setPointerCapture(e.pointerId);
    const list = movable(grip).map((c) => ({ el: cards[c], ...spot(grip.from, indexOf(c)) }));
    press = { id: e.pointerId, x: e.clientX, y: e.clientY, grip, cards: list, dragging: false };
  });

  tableEl.addEventListener("pointermove", (e) => {
    if (!press || e.pointerId !== press.id) return;
    const dx = e.clientX - press.x, dy = e.clientY - press.y;
    if (!press.dragging) {
      if (Math.hypot(dx, dy) < DRAG_PX || !press.cards.length) return;
      press.dragging = true;
      press.cards.forEach(({ el }, i) => {
        el.classList.add("drag");
        el.style.zIndex = String(400 + i);
      });
    }
    for (const { el, x, y } of press.cards) el.style.transform = `translate(${x + dx}px, ${y + dy}px)`;
    const next = dropPlace(press.grip, press.cards[0].x + dx, press.cards[0].y + dy);
    if (next !== over) {
      over = next;
      mark();
    }
  });

  function release(e: PointerEvent, canceled: boolean) {
    if (!press || e.pointerId !== press.id) return;
    const { grip, dragging, cards: list, x, y } = press;
    const to = over;
    press = null;
    over = -1;
    if (dragging) {
      list.forEach(({ el }) => el.classList.remove("drag"));
      if (canceled || to < 0 || !changed(game.move(grip.from, to, grip.count))) {
        paint();
        // Going home still means passing over the other cards.
        list.forEach(({ el }, i) => (el.style.zIndex = String(200 + i)));
      }
      return;
    }
    if (canceled || Math.hypot(e.clientX - x, e.clientY - y) > DRAG_PX * 2) return;
    if (grip.from === STOCK) return void draw();
    // The second half of a double-click would land on whatever the first uncovered.
    const again = e.timeStamp - lastTap.time < 300 && Math.hypot(e.clientX - lastTap.x, e.clientY - lastTap.y) < 12;
    lastTap = { time: e.timeStamp, x: e.clientX, y: e.clientY };
    if (!again && grip.count && !isFoundation(grip.from) && grip.from !== AWAY) act(grip);
  }
  tableEl.addEventListener("pointerup", (e) => release(e, false));
  tableEl.addEventListener("pointercancel", (e) => release(e, true));

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const sel of [".topbar", ".message", ".toolbar"]) $(sel).addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target === dialog || target === picker) return (target as HTMLDialogElement).close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-family], [data-suits]");
    if (!t) return;
    stopAuto();
    if (t.dataset.suits) return chooseSuits(Number(t.dataset.suits));
    if (t.dataset.family) {
      picker.close();
      if (t.dataset.family !== family) play(t.dataset.family as Family);
      return;
    }
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": comment(); dialog.showModal(); break;
      case "pick": comment(); pick(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": nextHint(); break;
      case "new": newGame(); break;
      case "restart": dialog.close(); changed(game.restart(), "deal"); break;
    }
  });

  /** Say which it will be, or deal it now if this one hasn't been started. */
  function chooseSuits(choice: number) {
    suitChoice = choice;
    store(SUITS_KEY, String(choice));
    markSuits();
    if (family === "spider" && !game.canUndo) return redeal();
    say(`Your next Spider deal will have ${SUIT_WORDS[choice]}.`);
  }
  const markSuits = () =>
    dialog.querySelectorAll<HTMLElement>("[data-suits]").forEach((b, i) => b.setAttribute("aria-pressed", String(i === suitChoice)));
  markSuits();

  bindOptions(dialog, OPTIONS_KEY, options, (name) => {
    if (name === "right") return fit();
    // Changing the draw partway would break the promise that the deal can be won.
    if (family === "klondike" && !game.canUndo) return redeal();
    say(`Your next Klondike deal will draw ${options.three ? "three" : "one"}.`);
  });

  /* ---------- Keyboard ---------- */
  function announce() {
    if (!cursor) return;
    const { from, count } = cursor;
    const n = isColumn(from) ? from + 1 : 0;
    const name = n ? `Column ${n}` : from === STOCK ? "Stock" : from === WASTE ? "Waste" : isFoundation(from) ? "Foundation" : `Free cell ${from - CELLS + 1}`;
    const list = gripped({ from, count: Math.max(1, count) });
    if (isSpot(from)) return void (spokenEl.textContent = list.map((c) => spoken(face(c))).join());
    const what = !list.length ? "empty" : from === STOCK ? `${piles[STOCK].length} cards` : list.map((c) => spoken(face(c))).join(", ");
    spokenEl.textContent = `${name}, ${what}`;
  }

  /** In a spread, the places that arrow keys go to. */
  const reachable = () => [...(spread()?.spots ?? []).map((_, i) => SPOTS + i), ...(once() ? [] : [WASTE])].filter((p) => game.free(p)).concat(STOCK);

  /** The one that's closest, going in one direction if there is one. */
  function closest(p: number, among: number[], dx = 0, dy = 0) {
    const from = origin(p);
    const away = (q: number) => {
      const x = origin(q).x - from.x, y = origin(q).y - from.y;
      const ahead = x * dx + y * dy;
      if (!dx && !dy) return Math.hypot(x, y);
      // Straying to the side counts for more than going farther.
      return ahead > 1 ? ahead + 3 * Math.abs(dx ? y : x) : Infinity;
    };
    const best = among.reduce((a, b) => (away(b) < away(a) ? b : a), among[0]);
    return best !== undefined && away(best) < Infinity ? best : undefined;
  }

  function step(dx: number, dy: number) {
    if (spread()) {
      const from = cursor ? closest(cursor.from, reachable(), dx, dy) : reachable()[0];
      if (from !== undefined) cursor = { from, count: 1 };
      mark();
      return announce();
    }
    const top = topRow().filter((p): p is number => p !== null);
    if (!cursor) cursor = { from: 0, count: 1 };
    else if (dx) {
      const row = isColumn(cursor.from) ? Array.from({ length: columns() }, (_, i) => i) : top;
      cursor = { from: row[(row.indexOf(cursor.from) + dx + row.length) % row.length], count: 1 };
    } else if (isColumn(cursor.from)) {
      const more = { from: cursor.from, count: cursor.count - dy };
      if (!held && more.count > 0 && movable(more).length === more.count) cursor = more;
      else if (dy < 0) cursor = { from: nearest(cursor.from, top), count: 1 };
    } else if (dy > 0) {
      cursor = { from: nearest(cursor.from, Array.from({ length: columns() }, (_, i) => i)), count: 1 };
    }
    mark();
    announce();
  }
  const nearest = (p: number, among: number[]) => {
    const away = (q: number) => Math.abs(origin(q).x - origin(p).x);
    return among.reduce((a, b) => (away(b) < away(a) ? b : a));
  };

  function pickOrDrop() {
    if (!cursor) return step(0, 0);
    if (spread()) {
      cursor.from === STOCK ? draw() : act(cursor);
      return announce();
    }
    if (held) {
      const { from, count } = held;
      // Any foundation will do, as when dragging.
      const to = isFoundation(cursor.from) ? game.targets(from, count).find(isFoundation) ?? -1 : cursor.from;
      if (to === from) held = null;
      else if (to < 0 || !changed(game.move(from, to, count))) return deny(gripped(held));
    } else if (cursor.from === STOCK) {
      draw();
    } else if (movable(cursor).length) {
      held = { ...cursor };
    }
    mark();
    announce();
  }

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function onKey(e: KeyboardEvent) {
    if (dialog.open || picker.open || press || e.altKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (["Shift", "Control", "Meta"].includes(k)) return;
    if (auto !== undefined) {
      stopAuto();
      comment();
    }
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button")) return;
    if (ARROWS[k]) {
      step(...ARROWS[k]);
      return e.preventDefault();
    }
    if (e.repeat && !["u", "r", "d"].includes(k)) return;
    switch (k) {
      case " ": pickOrDrop(); break;
      case "Enter":
        if (!cursor || spread()) pickOrDrop();
        else if (cursor.from === STOCK) draw();
        else if (held || movable(cursor).length) send(held ?? cursor);
        announce();
        break;
      case "d": draw(); break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        if (!held) cursor = null;
        held = null;
        mark();
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  const ro = new ResizeObserver(fit);
  ro.observe(tableEl);
  let last: string | null = null;
  try {
    last = localStorage.getItem(LAST_KEY);
  } catch {
    // Blocked storage: start with Klondike.
  }
  play(isFamily(last) ? last : "klondike");

  return () => {
    stopAuto();
    clearTimeout(settle);
    ro.disconnect();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
