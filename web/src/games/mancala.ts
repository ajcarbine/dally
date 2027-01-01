import "./mancala.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { play, type Sound } from "../sound";
import { hollow as floor, KINDS, slab, stone } from "../stones";
import { messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { Mancala, randomSeed } from "../wasm";

// The stones in the stores are the score. They last only as long as the game.

const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const STONES = [3, 4, 5, 6];

// Hollows are numbered the way stones are sown, as in the Rust core: 0–5 are the first side's pits
// and 6 is its store, then 7–12 and 13 are the other side's.
const PITS = 6, HOLLOWS = 14;
const sideOf = (h: number) => Number(h > PITS);
const pitOf = (h: number) => h % (PITS + 1);
const hollowOf = (side: number, pit: number) => side * (PITS + 1) + pit;
const storeOf = (side: number) => hollowOf(side, PITS);
const isStore = (h: number) => pitOf(h) === PITS;
const across = (h: number) => 2 * PITS - h;
const EVERY = Array.from({ length: HOLLOWS }, (_, h) => h);

const SAVE_KEY = "dally.mancala";
/** Before the computer moves, so there's time to see what just happened. */
const THINK_MS = 650;
/** Between stones. A big handful goes faster, so that it takes no longer than `HANDFUL_MS`. */
const STONE_MS = 170, HANDFUL_MS = 1700;
/** Picking a handful up, seeing what's captured, and putting it away. */
const LIFT_MS = 220, SEE_MS = 380, TAKE_MS = 420;
/** A press this long shows where the stones would go, and doesn't sow them. */
const HOLD_MS = 320;

const KEYS = [
  ["Arrows", "Move between pits"],
  ["Space", "Sow / skip ahead"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New game"],
];

interface Settings {
  two: boolean;
  level: number;
  stones: number;
  first: number;
}
/** A move, from the Rust core. */
interface Move {
  from: number;
  captured: number;
  again: boolean;
  path: number[];
}

const count = (n: number) => `${n || "no"} ${n === 1 ? "stone" : "stones"}`;
const namesOf = (two: boolean) => (two ? ["Player 1", "Player 2"] : ["You", "Computer"]);

export function mountMancala(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})" aria-label="${label}">${icon}<span class="label">${label}</span></button>`;
  const choice = (part: string, label: string, values: (string | number)[]) =>
    `<div class="mc-choice" data-row="${part}"><span>${label}</span><div class="segmented" role="group" aria-label="${label}">${values.map((v, k) => `<button data-part="${part}" data-value="${k}">${v}</button>`).join("")}</div></div>`;

  root.innerHTML = `
    <main class="screen game mancala">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Mancala</h1>
        <button class="btn mc-kind" data-act="kind" aria-haspopup="dialog" title="Opponent, level, and stones"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="mc-stage" role="group" aria-label="Mancala board">
        <div class="mc-slab"></div>
        ${EVERY.map((h) => (isStore(h) ? `<div class="mc-hollow store" role="img" data-hollow="${h}">${floor}</div>` : `<button class="mc-hollow" data-hollow="${h}">${floor}</button>`)).join("")}
        ${EVERY.map((h) => (isStore(h) ? `<div class="mc-tag" aria-hidden="true"><span></span><b></b></div>` : `<b class="mc-count" aria-hidden="true"></b>`)).join("")}
        <div class="mc-stones" aria-hidden="true"></div>
      </div>
      <div class="sr-only" data-log role="log"></div>
      ${messageHtml}
      <div class="toolbar">
        ${tool("undo", icons.undo, "Undo", "U")}
        ${tool("redo", icons.redo, "Redo", "R")}
        ${tool("hint", icons.hint, "Hint", "H")}
        ${tool("new", icons.refresh, "New game", "N")}
      </div>
      ${optionsHtml({}, `<button class="btn" data-act="restart">Start over</button>`, KEYS)}
      <dialog class="options mc-new" aria-label="New game">
        <div class="options-sheet">
          <header><h2>New game</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          ${choice("two", "Opponent", ["Computer", "Person"])}
          ${choice("level", "Level", LEVELS)}
          ${choice("stones", "Stones in each pit", STONES)}
          ${choice("first", "Goes first", ["", ""])}
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".mancala");
  const stage = $(".mc-stage");
  const slabEl = $(".mc-slab");
  const stonesEl = $(".mc-stones");
  const logEl = $("[data-log]");
  const hollowEls = [...root.querySelectorAll<HTMLElement>(".mc-hollow")];
  /** The number for each pit, and the name and number for each store. */
  const countEls = [...root.querySelectorAll<HTMLElement>(".mc-count, .mc-tag")];
  const say = messageStrip(root);
  const dialog = $<HTMLDialogElement>(".options:not(.mc-new)");
  const newDialog = $<HTMLDialogElement>(".mc-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, newBtn] = ["undo", "redo", "hint", "new"].map(button);
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  let game!: Mancala;
  /** The stones drawn in each hollow. While they're being sown, this is behind the game. */
  let piles: number[][] = [];
  let hand: number[] = [];
  let stoneEls: HTMLElement[] = [];
  /** The move whose start and end are marked. */
  let shown: { from: number; last?: number; taken?: number } | null = null;
  let hint: { pit: number; text: string } | null = null;
  /** The pit a mouse is on, or that's being held. */
  let pointed = -1;
  /** The game that New game replaced, until you do something in the new one. */
  let previous: Uint8Array | null = null;
  let timer: number | undefined;

  const names = () => namesOf(game.two);
  const verb = (side: number, one: string, other: string) => (side === 0 && !game.two ? one : other);
  const whose = (side: number) => (side === 0 && !game.two ? "Your" : `${names()[side]}'s`);

  function read(flat: Uint8Array): Move | null {
    if (!flat.length) return null;
    const [from, captured, again, ...path] = flat;
    return { from, captured, again: again === 1, path };
  }
  /** What sowing from this hollow would do, if it's yours to sow from. */
  const look = (h: number) => (h >= 0 && game.yours && !isStore(h) && sideOf(h) === game.turn ? read(game.look(pitOf(h))) : null);

  /* ---------- Layout ---------- */
  // In pixels. Pits are `along` the board by `over` it, and the board stands upright if that makes
  // them larger. It's turned clockwise, so the first side is on the left and its store is at the bottom.
  let upright = false, along = 0, over = 0, size = 0;
  /** What the numbers by the pits take up, and the names at the ends. */
  const NUMBER = 32;
  const NAME = { up: 42, flat: 92 };
  /** The board's edge, as a share of a pit. */
  const EDGE = 0.2;
  let spots: { x: number; y: number; w: number; h: number }[] = [];

  function fit() {
    if (!game) return;
    const [W, H] = [stage.clientWidth, stage.clientHeight];
    const pit = (up: boolean) => {
      const a = ((up ? H : W) - 2 * (up ? NAME.up : NAME.flat)) / (8 + 2 * EDGE);
      const b = ((up ? W : H) - 2 * NUMBER) / (2 + 2 * EDGE);
      return [Math.min(a, b * 1.25, 120), Math.min(b, a * 1.35, 130)];
    };
    const [up, flat] = [pit(true), pit(false)];
    upright = Math.min(...up) > Math.min(...flat);
    [along, over] = upright ? up : flat;
    size = Math.sqrt(along * over) * 0.34;
    stage.classList.toggle("upright", upright);
    const turned = (x: number, y: number, w: number, h: number) => (upright ? { x: W / 2 - y, y: H / 2 + x, w: h, h: w } : { x: W / 2 + x, y: H / 2 + y, w, h });
    const put = (el: HTMLElement, { x, y, w, h }: { x: number; y: number; w: number; h: number }) => {
      el.style.cssText = `left:${x - w / 2}px;top:${y - h / 2}px;width:${w}px;height:${h}px`;
    };

    const [length, depth] = [along * (8 + 2 * EDGE), over * (2 + 2 * EDGE)];
    put(slabEl, turned(0, 0, length, depth));
    slabEl.style.borderRadius = `${Math.min(along, over) * 0.42}px`;
    slabEl.innerHTML = slab(upright);
    spots = EVERY.map((h) => {
      const [way, pit] = [sideOf(h) ? -1 : 1, pitOf(h)];
      // A store is as long as both rows.
      return isStore(h) ? turned(way * along * 3.5, 0, along * 0.8, over * 1.9) : turned(way * along * (pit - 2.5), way * over * 0.5, along * 0.88, over * 0.88);
    });
    EVERY.forEach((h) => {
      const way = sideOf(h) ? -1 : 1;
      put(hollowEls[h], spots[h]);
      if (isStore(h)) put(countEls[h], turned(way * (length + (upright ? NAME.up : NAME.flat)) * 0.5, 0, upright ? NAME.up : NAME.flat, upright ? 180 : 60));
      else put(countEls[h], turned(way * along * (pitOf(h) - 2.5), way * (depth + NUMBER) * 0.5, upright ? 30 : along, NUMBER));
    });
    stage.style.setProperty("--size", `${size}px`);
    stage.classList.add("still");
    EVERY.forEach(arrange);
    void stage.offsetWidth; // so it lands before transitions are back
    stage.classList.remove("still");
  }

  /** Where the `i`th of `n` stones goes in a hollow. One that's there already hardly moves for another. */
  function place(h: number, i: number, n: number) {
    const spot = spots[h];
    const [w, d] = [spot.w - size * 1.12, spot.h - size * 1.12];
    if (isStore(h)) {
      // Each goes in the widest gap along it. Steps of the golden ratio do that.
      const [far, side] = [0.618, 0.414].map((step) => ((0.5 + i * step) % 1) * 2 - 1);
      const [u, v] = w > d ? [far * (1 - 0.1 * side * side), side] : [side, far * (1 - 0.1 * side * side)];
      return { x: spot.x + (u * w) / 2, y: spot.y + (v * d) / 2 };
    }
    const room = Math.max(n, (0.5 * spot.w * spot.h) / (size * size));
    const [turn, far] = [i * 2.4 + h, Math.sqrt((i + 0.45) / room)];
    return { x: spot.x + (Math.cos(turn) * far * w) / 2, y: spot.y + (Math.sin(turn) * far * d) / 2 };
  }

  function move(s: number, { x, y }: { x: number; y: number }, z: number) {
    const el = stoneEls[s];
    el.style.translate = `${x - size / 2}px ${y - size / 2}px`;
    el.style.zIndex = String(z);
  }
  function arrange(h: number) {
    piles[h].forEach((s, i) => move(s, place(h, i, piles[h].length), i));
    const n = piles[h].length;
    (isStore(h) ? countEls[h].lastElementChild! : countEls[h]).textContent = String(n);
    countEls[h].classList.toggle("none", !n);
  }
  /** What's in hand, above a hollow. */
  function carry(h: number) {
    hand.forEach((s, i) => {
      const [turn, far] = [i * 2.4, Math.sqrt(i) * size * 0.3];
      move(s, { x: spots[h].x + Math.cos(turn) * far, y: spots[h].y + Math.sin(turn) * far - size * 0.5 }, 100 + i);
    });
  }

  /** Draw what's in the game, moving as few stones as it takes. */
  function settle() {
    const want = game.hollows();
    const spare = [...hand, ...piles.flatMap((p, h) => p.splice(want[h]))];
    hand.forEach((s) => stoneEls[s].classList.remove("held"));
    hand = [];
    piles.forEach((p, h) => p.push(...spare.splice(0, want[h] - p.length)));
    EVERY.forEach(arrange);
  }

  function build() {
    const total = game.stones * PITS * 2;
    stoneEls = Array.from({ length: total }, (_, s) => {
      const el = document.createElement("i");
      el.className = "mc-stone";
      el.innerHTML = stone((s * 3 + Math.floor(s / 7)) % KINDS);
      el.style.rotate = `${(s * 137) % 360}deg`;
      return el;
    });
    stonesEl.replaceChildren(...stoneEls);
    hand = [];
    piles = EVERY.map(() => []);
    // Settled by `fit`, which has to measure first.
    let next = 0;
    game.hollows().forEach((n, h) => (piles[h] = Array.from({ length: n }, () => next++)));
  }

  /* ---------- Painting ---------- */
  function paint() {
    const turn = busy() ? sowing : game.turn;
    countEls.forEach((el, h) => el.classList.toggle("turn", sideOf(h) === turn));
    const hollows = game.hollows();
    hollowEls.forEach((el, h) => {
      const side = sideOf(h);
      if (isStore(h)) return el.setAttribute("aria-label", `${whose(side)} store, ${count(hollows[h])}`);
      const next = look(h);
      const then = !next ? "" : next.captured ? `, captures ${next.captured}` : next.path.at(-1) === storeOf(side) ? `, ends in ${verb(side, "your", "the")} store` : "";
      el.setAttribute("aria-label", `${whose(side)} pit ${pitOf(h) + 1}, ${count(hollows[h])}${then}`);
      el.setAttribute("aria-disabled", String(!next));
    });
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = !game.yours;
    newBtn.classList.toggle("primary", game.turn < 0);
    mark();
  }

  /** Where the last move began and ended, or what the next one would do. */
  function mark() {
    const focused = hollowEls.findIndex((el) => el.matches(":focus-visible"));
    const next = busy() ? null : (look(pointed) ?? look(hint ? hollowOf(game.turn, hint.pit) : -1) ?? look(focused));
    const last = next ? next.path.at(-1)! : shown?.last;
    const taken = next ? (next.captured ? across(last!) : undefined) : shown?.taken;
    const hinted = hint && !busy() ? hollowOf(game.turn, hint.pit) : -1;
    hollowEls.forEach((el, h) => {
      el.classList.toggle("open", !busy() && !!look(h));
      el.classList.toggle("from", h === (next ?? shown)?.from);
      el.classList.toggle("way", !!next?.path.includes(h));
      el.classList.toggle("last", h === last);
      el.classList.toggle("taken", h === taken);
      el.classList.toggle("hint", h === hinted);
    });
    const ended = game.turn < 0 && !busy();
    const [a, b] = [0, 1].map((side) => piles[storeOf(side)].length);
    [0, 1].forEach((side) => hollowEls[storeOf(side)].classList.toggle("won", ended && (side ? b >= a : a >= b)));
  }

  /* ---------- Sowing ---------- */
  // Each step happens, and then waits. A tap runs the rest of them at once.
  let steps: { run: () => void; wait: number }[] = [];
  let sowing = -1;
  const busy = () => sowing >= 0;

  function advance() {
    const step = steps.shift();
    if (!step) return arrive();
    step.run();
    timer = window.setTimeout(advance, step.wait);
  }

  /** Draw the move that the game has just made, one stone at a time. */
  function show() {
    const { from, captured, path } = read(game.last())!;
    const side = sideOf(from), home = storeOf(side), last = path.at(-1)!;
    sowing = side;
    hint = null;
    pointed = -1;
    shown = { from };
    const wait = Math.min(STONE_MS, HANDFUL_MS / path.length);
    const take = (from: number[], to: number) => {
      from.forEach((h) => piles[to].push(...piles[h].splice(0)));
      [...from, to].forEach(arrange);
    };
    steps = [
      {
        run: () => {
          hand = piles[from].splice(0);
          hand.forEach((s) => stoneEls[s].classList.add("held"));
          arrange(from);
          carry(from);
          mark();
        },
        wait: LIFT_MS,
      },
      ...path.map((h, i) => ({
        run: () => {
          const s = hand.shift()!;
          stoneEls[s].classList.remove("held");
          piles[h].push(s);
          arrange(h);
          carry(h);
          play("stone", 0.94 + Math.min(i, 12) * 0.015);
          if (h !== last || i < path.length - 1) return;
          shown = { from, last, taken: captured ? across(last) : undefined };
          mark();
        },
        wait: i < path.length - 1 ? wait : captured ? SEE_MS : LIFT_MS,
      })),
    ];
    if (captured) steps.push({ run: () => (take([last, across(last)], home), play("stones")), wait: TAKE_MS });
    if (game.turn < 0) {
      // Each side keeps what's left on it.
      const left = () => [0, 1].forEach((s) => take(EVERY.filter((h) => !isStore(h) && sideOf(h) === s), storeOf(s)));
      steps.push({ run: () => (left(), play("stones")), wait: TAKE_MS });
    }
    steps.at(-1)!.wait = Math.max(steps.at(-1)!.wait, LIFT_MS);
    clearTimeout(timer);
    log(side, last, path.length);
    advance();
    paint();
  }

  /** The stones are where they belong. */
  function arrive() {
    sowing = -1;
    steps = [];
    settle();
    const last = read(game.last())!;
    if (game.turn < 0) {
      const [a, b] = [game.hollows()[storeOf(0)], game.hollows()[storeOf(1)]];
      play(a >= b || game.two ? "win" : "lost");
      shown = null;
    } else if (last.again) play("catch");
    paint();
    carryOn();
  }

  /** Put every stone where it ends up, without waiting. */
  function skip() {
    clearTimeout(timer);
    const { from, captured, path } = read(game.last())!;
    shown = { from, last: path.at(-1), taken: captured ? across(path.at(-1)!) : undefined };
    arrive();
  }

  /** Forget anything that's under way. */
  function stop() {
    clearTimeout(timer);
    steps = [];
    sowing = -1;
    hint = null;
  }

  /** Do something soon, but not behind a sheet. */
  function later(run: () => void, ms: number) {
    timer = window.setTimeout(() => (document.querySelector("dialog[open]") ? later(run, ms) : run()), ms);
  }

  function carryOn() {
    clearTimeout(timer);
    comment();
    if (game.turn >= 0 && !game.yours) later(step, THINK_MS);
  }

  function step() {
    if (!game.step()) return;
    persist();
    show();
  }

  /** For screen readers: what the computer does. */
  function log(side: number, last: number, stones: number) {
    if (game.two || side === 0) return;
    const line = document.createElement("p");
    const where = isStore(last) ? "its store" : `${sideOf(last) === side ? "its" : "your"} pit ${pitOf(last) + 1}`;
    line.textContent = `Computer sowed ${count(stones)}, ending in ${where}`;
    logEl.append(line);
    while (logEl.childElementCount > 10) logEl.firstElementChild!.remove();
  }

  /* ---------- Messages ---------- */
  function comment() {
    if (hint) return;
    if (previous) {
      const old = previous;
      return say("", {
        label: "Restore last game",
        run: () => {
          const back = Mancala.load(old);
          if (back) open(back);
        },
      });
    }
    if (game.turn < 0) {
      const [a, b] = [game.hollows()[storeOf(0)], game.hollows()[storeOf(1)]];
      const text = a === b ? `Tied at ${a}` : `${names()[Number(b > a)]} won, ${Math.max(a, b)} to ${Math.min(a, b)}`;
      return say(text, { label: "New game", run: () => newGame() });
    }
    const last = read(game.last());
    if (!last) return say("");
    const side = sideOf(last.from), name = names()[side];
    say(last.again ? `${name} ${verb(side, "go", "goes")} again` : last.captured ? `${name} captured ${last.captured}` : "");
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function load(): Mancala | undefined {
    try {
      return Mancala.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  function open(next: Mancala, replaced: Uint8Array | null = null) {
    stop();
    game?.free();
    game = next;
    previous = replaced;
    logEl.replaceChildren();
    button("kind").innerHTML = `<span>${game.two ? "Two players" : LEVELS[game.level]}</span>${icons.back}`;
    [0, 1].forEach((side) => (countEls[storeOf(side)].firstElementChild!.textContent = names()[side]));
    build();
    fit();
    remember();
    persist();
    carryOn();
  }

  /** Mark the last move again, after anything but sowing. */
  function remember() {
    const last = game.turn < 0 ? null : read(game.last());
    shown = last && { from: last.from, last: last.path.at(-1), taken: last.captured ? across(last.path.at(-1)!) : undefined };
    paint();
  }

  /** Going first is an advantage, so it goes to the other side each time. */
  const nextUp = (): Settings => ({ two: game.two, level: game.level, stones: game.stones, first: 1 - game.first });

  function newGame({ two, level, stones, first } = nextUp()) {
    // Never ask "are you sure?"; just make it easy to go back.
    const replaced = game.canUndo && game.turn >= 0 ? game.save() : null;
    open(new Mancala(two, level, stones, first, ...randomSeed()), replaced);
    play("stones");
  }

  /* ---------- New game ---------- */
  let next: Settings;

  function paintNext() {
    const on: Record<string, number> = { two: Number(next.two), level: next.level, stones: STONES.indexOf(next.stones), first: next.first };
    newDialog.querySelectorAll<HTMLElement>("[data-part]").forEach((b) => {
      const { part, value } = b.dataset;
      b.setAttribute("aria-pressed", String(on[part!] === Number(value)));
      if (part === "first") b.textContent = namesOf(next.two)[Number(value)];
    });
    $(`[data-row="level"]`).hidden = next.two;
  }

  function choose() {
    next = nextUp();
    paintNext();
    newDialog.showModal();
  }

  /* ---------- Moves ---------- */
  function deny(h: number) {
    if (!still.matches) hollowEls[h].animate({ translate: ["0", "-3px", "3px", "-2px", "0"] }, { duration: 220 });
  }

  function sow(h: number) {
    if (!look(h)) return deny(h);
    stop();
    previous = null;
    settle();
    game.sow(pitOf(h));
    persist();
    show();
    say("");
  }

  /** A tap or a press on the board, on a pit or not. */
  function tap(h: number) {
    if (busy()) {
      // During your own move, a tap on a pit is the next one, if you go again.
      const yours = sowing === game.turn && !!look(h);
      skip();
      return yours ? sow(h) : undefined;
    }
    if (game.turn >= 0 && !game.yours) {
      clearTimeout(timer);
      return step();
    }
    if (h >= 0 && game.turn >= 0) sow(h);
  }

  function travel(go: () => boolean, sound: Sound = "undo") {
    if (!go()) return;
    stop();
    previous = null;
    play(sound);
    settle();
    remember();
    persist();
    carryOn();
  }
  const undo = () => travel(() => game.undo());
  const redo = () => travel(() => game.redo());

  /* ---------- Hint ---------- */
  function showHint() {
    if (busy()) skip();
    if (!game.yours) return;
    if (hint) return sow(hollowOf(game.turn, hint.pit));
    const [pit, why, stones] = game.hint()!;
    const side = game.turn;
    hint = {
      pit,
      text: [
        "Comes out ahead a few moves from now",
        `Ends in ${verb(side, "your", "the")} store, so ${verb(side, "you go", `${names()[side]} goes`)} again`,
        `Captures ${stones}`,
        `Stops ${names()[1 - side] === "You" ? "you" : names()[1 - side]} from capturing ${stones}`,
      ][why],
    };
    say(hint.text, { label: "Sow", run: showHint }, {
      label: "Dismiss hint",
      dismiss: true,
      run: () => {
        hint = null;
        mark();
        comment();
      },
    });
    mark();
  }

  /* ---------- Pointer ---------- */
  const hollowAt = (e: Event) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>(".mc-hollow");
    return el ? Number(el.dataset.hollow) : -1;
  };
  let holding: number | undefined;
  let held = false;

  function point(h: number) {
    if (pointed === h) return;
    pointed = h;
    mark();
  }

  // A mouse that's only resting on a pit would hide what the computer just did.
  stage.addEventListener("pointermove", (e) => e.pointerType === "mouse" && (e.movementX || e.movementY) && point(hollowAt(e)));
  stage.addEventListener("pointerleave", () => point(-1));
  stage.addEventListener("pointerdown", (e) => {
    held = false;
    clearTimeout(holding);
    if (e.pointerType === "mouse" || busy()) return;
    const h = hollowAt(e);
    if (!look(h)) return;
    holding = window.setTimeout(() => {
      held = true;
      point(h);
    }, HOLD_MS);
  });
  for (const end of ["pointerup", "pointercancel"]) {
    stage.addEventListener(end, (e) => {
      clearTimeout(holding);
      if ((e as PointerEvent).pointerType !== "mouse") point(-1);
    });
  }
  stage.addEventListener("click", (e) => {
    if (held) return void (held = false);
    tap(hollowAt(e));
  });
  stage.addEventListener("focusin", mark);
  stage.addEventListener("focusout", () => queueMicrotask(() => stage.isConnected && mark()));

  // Clicking shouldn't take focus: Space would then press the same thing again.
  for (const sel of [".topbar", ".mc-stage", ".message", ".toolbar"]) $(sel).addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-part]");
    if (!t) return;
    const value = Number(t.dataset.value);
    switch (t.dataset.part) {
      case "two": next.two = value === 1; return paintNext();
      case "level": next.level = value; return paintNext();
      case "stones": next.stones = STONES[value]; return paintNext();
      case "first": next.first = value; return paintNext();
    }
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": t.closest("dialog")!.close(); break;
      case "kind": choose(); break;
      case "start":
        newDialog.close();
        newGame(next);
        break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": showHint(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        travel(() => game.restart(), "stones");
        break;
    }
  });

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  /** Left and right along a row, or up and down when the board is upright, and then across to the other one. */
  function arrow([dx, dy]: [number, number]) {
    const now = hollowEls.indexOf(document.activeElement as HTMLElement);
    if (now < 0) {
      const side = Math.max(0, game.two ? game.turn : 0);
      const first = EVERY.slice(hollowOf(side, 0), storeOf(side)).find((h) => game.hollows()[h]);
      return hollowEls[first ?? 0].focus();
    }
    const [way, turned] = upright ? [dy, -dx] : [dx, dy];
    const side = sideOf(now);
    const pit = pitOf(now) + (side ? -way : way);
    // The first side is below the other, or to the left of it.
    if (way) hollowEls[hollowOf(side, Math.max(0, Math.min(PITS - 1, pit)))].focus();
    else if (turned > 0 === (side === 1)) hollowEls[across(now)].focus();
  }

  function onKey(e: KeyboardEvent) {
    if (document.querySelector("dialog[open]") || e.altKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if (ARROWS[k]) {
      arrow(ARROWS[k]);
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") {
      // Held down on a pit, it would sow again and again.
      if (k === " " || k === "Enter") e.preventDefault();
      return;
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button, a")) return;
    switch (k) {
      case " ":
      case "Enter":
        if (busy() || !game.yours) tap(-1);
        else arrow([0, 0]);
        break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": showHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (!say.dismiss()) (document.activeElement as HTMLElement)?.blur();
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  const ro = new ResizeObserver(fit);
  ro.observe(stage);
  open(load() ?? new Mancala(false, 0, 4, 0, ...randomSeed()));

  return () => {
    clearTimeout(timer);
    clearTimeout(holding);
    ro.disconnect();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
