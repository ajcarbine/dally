import "./bridges.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, stagger, store } from "../ui";
import { Bridges, randomSeed } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

/** Short side first. Long boards turn sideways where the screen is wide. */
const SIZES: [number, number][] = [[7, 7], [8, 11], [10, 14]];
const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const WIDE = "(min-width: 760px), (orientation: landscape) and (max-height: 520px)"; // as in bridges.css

const SAVE_KEY = "dally.bridges";
const OPTIONS_KEY = "dally.bridges.options";
const LONG_PRESS_MS = 340;
/** Taps on one way closer together than this are one move. */
const TAPS_MS = 1000;
/** How long the bridge that's in the way shows. */
const STOP_MS = 600;
/** How far off a press still counts, on a screen where squares are small. */
const REACH_PX = 22;
/** How far a press can slip and still be a tap. */
const SLIP_PX = 9;
/** An island's size, in squares. */
const RADIUS = 0.41;

const OPTIONS = {
  clashes: { label: "Mark broken rules", on: true },
  done: { label: "Dim finished islands", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Shift+Arrows", "Bridge, two, none, clear"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
];

// From the Rust core: what a way holds besides 0 to 2 bridges, and the reasons for a hint.
const NONE = 3;
const STATES = ["clear", "1 bridge", "2 bridges", "ruled out"];
const NEEDED = 0, LINK = 1, APART = 2;

interface Island {
  x: number;
  y: number;
  number: number;
}
/** Two islands that could be joined. */
interface Way {
  ends: [number, number];
  /** The most bridges it could have. */
  most: number;
  crosses: number[];
}

interface Hint {
  reason: number;
  /** What goes on each way. */
  ways: Map<number, number>;
  /** The islands it follows from. The one it's mostly about comes first. */
  islands: number[];
  /** Those that would be cut off otherwise. */
  group: number[];
  /** First press says where to look; the second explains. */
  explained: boolean;
}

const DIRECTIONS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

const f2 = (n: number) => n.toFixed(2);

/** Everything a way could show, for its class to pick from. */
function wayHtml(state: string, a: { x: number; y: number }, b: { x: number; y: number }): string {
  const across = a.y === b.y;
  // Along the way from its start, and to the side.
  const at = (along: number, aside: number) => (across ? `${f2(a.x + along)} ${f2(a.y + aside)}` : `${f2(a.x + aside)} ${f2(a.y + along)}`);
  const length = b.x - a.x + b.y - a.y;
  const line = (aside: number) => `M${at(0, aside)}L${at(length, aside)}`;
  const s = 0.09;
  const x = (c: number) => `M${at(c - s, -s)}L${at(c + s, s)}M${at(c - s, s)}L${at(c + s, -s)}`;
  const gap = RADIUS + 0.19;
  return `<g class="br-way ${state}"><path class="br-glow" d="${line(0)}"/><path class="br-one" d="${line(0)}"/><path class="br-two" d="${line(-0.12)}${line(0.12)}"/><path class="br-none" d="${x(gap)}${x(length - gap)}"/></g>`;
}
const islandHtml = ({ x, y, number }: Island) =>
  `<g class="br-island" transform="translate(${x} ${y})"><circle r="${RADIUS}"/><text y=".185">${number || ""}</text></g>`;

export function mountBridges(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;
  const sample = (n: number) => {
    const [a, b] = [{ x: 0, y: 0, number: 0 }, { x: 2, y: 0, number: 0 }];
    return `<svg viewBox="-.3 -.5 2.6 1.1">${wayHtml(`n${n}`, a, b)}${islandHtml(a)}${islandHtml(b)}</svg>`;
  };

  root.innerHTML = `
    <main class="screen game bridges">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Bridges</h1>
        <button class="btn br-kind" data-act="kind" aria-haspopup="dialog" title="Size and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="br-play">
        <div class="br-stage"><svg class="br-board" role="application" tabindex="0" aria-label="Bridges board"></svg></div>
        <div class="br-panel">
          ${messageHtml}
          <div class="br-tools">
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
         <ul class="br-legend">
           <li>${sample(1)} One bridge</li>
           <li>${sample(2)} Two</li>
           <li>${sample(NONE)} None</li>
           <li><b>Drag from an island</b> One, two, clear</li>
           <li><b>Tap between islands</b> One, two, none, clear</li>
           <li><b>Hold or right-click</b> The other way around</li>
           <li><b>Right-drag</b> None</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options br-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="segmented" role="group" aria-label="Size">${SIZES.map((_, k) => `<button data-size="${k}"></button>`).join("")}</div>
          <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends Element = HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".bridges");
  const boardEl = $<SVGSVGElement>(".br-board");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.br-new)");
  const newDialog = $<HTMLDialogElement>(".br-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, checkBtn, newBtn] = ["undo", "redo", "hint", "check", "new"].map(button);
  const kindBtn = button("kind");
  const wide = matchMedia(WIDE);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Bridges;
  let cursor = 0; // the island the arrow keys are on
  let keys = false; // show the cursor only while the keyboard is in use
  let near = { island: -1, way: -1 }; // what's under the mouse
  let stop: number[] = []; // bridges in the way of the one just tried
  let stopping: number | undefined;
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /** Width and height, for this screen. */
  const shape = (k: number) => (wide.matches ? [...SIZES[k]].reverse() : SIZES[k]);
  const sizeOf = (g: Bridges) => Math.max(0, SIZES.findIndex(([a, b]) => a * b === g.width * g.height));

  /* ---------- Board ---------- */
  let islands: Island[] = [];
  let ways: Way[] = [];
  /** The ways at each island. */
  let at: number[][] = [];
  let wayEls: SVGElement[] = [], islandEls: SVGElement[] = [];

  function build() {
    const i = game.islands(), w = game.ways();
    islands = Array.from({ length: i.length / 3 }, (_, n) => ({ x: i[n * 3], y: i[n * 3 + 1], number: i[n * 3 + 2] }));
    ways = Array.from({ length: w.length / 3 }, (_, k) => ({ ends: [w[k * 3], w[k * 3 + 1]], most: w[k * 3 + 2], crosses: [...game.crosses(k)] }));
    at = islands.map((_, n) => ways.flatMap(({ ends }, k) => (ends.includes(n) ? [k] : [])));
    const pad = 0.56;
    const [width, height] = [game.width - 1 + 2 * pad, game.height - 1 + 2 * pad];
    boardEl.setAttribute("viewBox", [-pad, -pad, width, height].map(f2).join(" "));
    screen.style.setProperty("--w", f2(width));
    screen.style.setProperty("--h", f2(height));
    boardEl.innerHTML = ways.map(({ ends: [a, b] }) => wayHtml("", islands[a], islands[b])).join("") + islands.map(islandHtml).join("");
    wayEls = [...boardEl.querySelectorAll<SVGElement>(".br-way")];
    islandEls = [...boardEl.querySelectorAll<SVGElement>(".br-island")];
  }

  /** How many bridges are on a way. */
  const count = (what: number) => (what === NONE ? 0 : what);
  const bridgesAt = (board: Uint8Array, i: number) => at[i].reduce((n, k) => n + count(board[k]), 0);

  /** Where an island could take another bridge. */
  function openWays(board: Uint8Array, i: number): Set<number> {
    if (i < 0) return new Set();
    const blocked = game.blocked();
    const full = (n: number) => bridgesAt(board, n) >= islands[n].number;
    return new Set(at[i].filter((k) => board[k] < ways[k].most && !blocked.includes(k) && !ways[k].ends.some(full)));
  }

  /** Left alone if it's the same, so nothing on it starts again. */
  function setClass(el: Element, cls: string) {
    if (el.getAttribute("class") !== cls) el.setAttribute("class", cls);
  }

  function paint() {
    const { solved } = game;
    const now = game.board();
    // Where one could go is as it stands, but the drag shows what letting go would do.
    const open = solved ? new Set() : openWays(now, drag ? drag.island : keys ? cursor : near.island);
    const board = now.slice();
    // If it can't go there, that's the bridge in its way.
    const barred = drag && drag.to >= 0 && count(drag.what) && game.blocked().includes(drag.to) ? ways[drag.to].crosses.filter((k) => count(now[k])) : stop;
    if (drag && drag.to >= 0 && barred === stop) board[drag.to] = drag.what;
    // Check's answer stands alone: what breaks a rule isn't always what's wrong.
    const [n, ...rest] = options.clashes && !drag && !wrong.size && !solved ? game.clashes() : [0];
    const bad = new Set(rest.slice(0, n)), cut = new Set(rest.slice(n));
    const explained = hint?.explained ? hint : null;
    // At first, only where to look: an island, a group of them, or a way.
    const pointed = new Set(!hint ? [] : explained ? [...hint.islands, ...hint.group] : hint.reason === LINK ? hint.group : hint.reason === NEEDED || hint.reason === APART ? hint.islands.slice(0, 1) : []);

    wayEls.forEach((el, k) => {
      let cls = `br-way n${explained?.ways.get(k) ?? board[k]}`;
      if (wrong.has(k) || barred.includes(k) || (cut.has(ways[k].ends[0]) && count(board[k]))) cls += " bad";
      if (hint?.ways.has(k) && !(pointed.size && !explained)) cls += " key";
      else if (k === (drag ? drag.to : near.way)) cls += " near";
      else if (open.has(k)) cls += " open";
      setClass(el, cls);
    });
    islandEls.forEach((el, i) => {
      let cls = "br-island";
      if (bad.has(i)) cls += " bad";
      else if (cut.has(i)) cls += " cut";
      else if (pointed.has(i)) cls += " key";
      else if (explained ? true : options.done && !hint && !solved && bridgesAt(board, i) === islands[i].number) cls += " dim";
      if (keys && !solved && i === cursor) cls += " cursor";
      setClass(el, cls);
    });

    boardEl.classList.toggle("solved", solved);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = solved;
    newBtn.classList.toggle("primary", solved);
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
  const sounds = moveSounds(() => {
    // Islands first, then those cut off from the rest.
    const [n, ...rest] = game.clashes();
    return rest.map((i, k) => (k < n ? i : i + islands.length));
  }, () => options.clashes);

  function load(): Bridges | undefined {
    try {
      return Bridges.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  function create(k: number, level: number): Bridges {
    const [x, y] = shape(k);
    return new Bridges(x, y, level, ...randomSeed());
  }

  function open(next: Bridges) {
    endDrag();
    game?.free();
    game = next;
    cursor = 0;
    near = { island: -1, way: -1 };
    stop = [];
    lastTap = null;
    quiet();
    build();
    kindBtn.innerHTML = `<span>${game.width}×${game.height} ${LEVELS[game.level]}</span>${icons.back}`;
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
          const old = Bridges.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- New puzzle ---------- */
  let pick = { size: 0, level: 0 };

  function paintPick() {
    newDialog.querySelectorAll<HTMLElement>("[data-size]").forEach((b, k) => {
      b.textContent = shape(k).join("×");
      b.setAttribute("aria-pressed", String(k === pick.size));
    });
    newDialog.querySelectorAll<HTMLElement>("[data-level]").forEach((b, k) => b.setAttribute("aria-pressed", String(k === pick.level)));
  }

  function choose() {
    pick = { size: sizeOf(game), level: game.level };
    paintPick();
    newDialog.showModal();
  }

  /* ---------- Moves ---------- */
  /** Light the islands in the order that the bridges reach them, starting from the way drawn last. */
  function celebrate(from: number) {
    const board = game.board();
    const away = islands.map(() => 0);
    const seen = new Set<number>(ways[from].ends);
    // A set takes in what's added to it as it goes.
    for (const i of seen) {
      for (const k of at[i]) {
        const to = other(k, i);
        if (!count(board[k]) || seen.has(to)) continue;
        seen.add(to);
        away[to] = away[i] + 1;
      }
    }
    stagger(islandEls, away);
  }

  /** `from` is the way that changed, or one of them. */
  function changed(from: number, sound: Sound) {
    quiet();
    if (game.solved) {
      celebrate(from);
      say("Solved!");
      play("win");
    }
    paint();
    persist();
    sounds(sound);
  }

  const soundOf = (what: number): Sound => (what === NONE ? "note" : what ? "link" : "erase");
  let lastTap: { way: number; at: number } | null = null;

  function put(k: number, what: number, tapped = false) {
    if (game.solved) return;
    const before = game.board()[k];
    // Ruling out takes a few taps, but only one undo.
    const now = performance.now();
    const again = tapped && lastTap?.way === k && now - lastTap.at < TAPS_MS;
    // Back where it started, there's no move left for the next tap to be part of.
    const moved = again ? game.refill(Uint32Array.of(k), Uint8Array.of(what)) : game.fill(Uint32Array.of(k), Uint8Array.of(what));
    if (before === what) return;
    if (!moved && !again) return inTheWay(k);
    lastTap = tapped && moved ? { way: k, at: now } : null;
    changed(k, soundOf(what));
    if (keys && !game.solved) announce(STATES[what]);
  }

  /** Bridges can't cross, so show the one that's stopping this. */
  function inTheWay(k: number) {
    const board = game.board();
    stop = ways[k].crosses.filter((c) => count(board[c]));
    announce("Another bridge is in the way");
    clearTimeout(stopping);
    stopping = window.setTimeout(() => {
      stop = [];
      paint();
    }, STOP_MS);
    paint();
  }

  /** One bridge, two, none, and clear, either way around. */
  function cycle(k: number, by: 1 | -1) {
    const what = game.board()[k];
    const steps = game.blocked().includes(k) ? [0, NONE] : ways[k].most > 1 ? [0, 1, 2, NONE] : [0, 1, NONE];
    put(k, steps[(steps.indexOf(what) + by + steps.length) % steps.length], true);
  }

  /** What dragging along a way does: another bridge, or none if there's no room for more. */
  function next(k: number, right: boolean): number {
    const what = game.board()[k];
    if (right) return what === NONE ? 0 : NONE;
    return what === NONE ? 1 : what < ways[k].most ? what + 1 : 0;
  }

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
      say(wrong.size === 1 ? "1 mistake" : `${wrong.size} mistakes`, {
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

  /** What to look for. The board shows where. */
  function nudge({ reason }: Hint): string {
    if (reason === NEEDED) return "One island";
    if (reason === LINK) return "A group and its ways out";
    return reason === APART ? "Keep the islands connected" : "Several islands together";
  }

  function explain({ reason, ways, islands: from, group }: Hint): string {
    const number = islands[from[0]]?.number;
    if (reason === NEEDED) return `Otherwise the ${number} can't be finished`;
    if (reason === LINK) return "Only way to connect these islands";
    if (reason === APART) return `Otherwise finishing the ${number} cuts islands off`;
    const none = [...ways.values()][0] === NONE;
    if (group.length) return none ? "A bridge here cuts islands off" : "Otherwise islands are cut off";
    return none ? "With a bridge here, these can't all be finished" : "Otherwise these can't all be finished";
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
      const { ways } = hint;
      if (game.fill(Uint32Array.from(ways.keys()), Uint8Array.from(ways.values()))) changed([...ways.keys()][0], soundOf([...ways.values()][0]));
      return;
    }
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: [...hint.ways.values()][0] === NONE ? "Rule out" : "Draw", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    const found = game.hint();
    if (!found) {
      // Nothing sound follows from a mistake, so that comes first.
      say("Mistake on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [reason, n, ...rest] = found;
    const pairs = Array.from({ length: n }, (_, i): [number, number] => [rest[i * 2], rest[i * 2 + 1]]);
    const [count, ...named] = rest.slice(n * 2);
    hint = { reason, ways: new Map(pairs), islands: named.slice(0, count), group: named.slice(count), explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  // A drag from an island adds a bridge the way it goes, however far that is. It can start from
  // between two islands too, along the way they'd be joined. A press that stays put between them
  // steps through everything that can go there.
  interface Drag {
    id: number;
    /** What it started on, or -1. */
    island: number;
    way: number;
    right: boolean;
    startX: number;
    startY: number;
    moved: boolean;
    held: boolean;
    /** The way it's along, or -1, and what letting go puts there. */
    to: number;
    what: number;
  }
  let drag: Drag | null = null;
  let hold: number | undefined;

  const other = (k: number, i: number) => (ways[k].ends[0] === i ? ways[k].ends[1] : ways[k].ends[0]);

  /** The way that leaves an island in this direction, or -1. */
  function toward(i: number, dx: number, dy: number): number {
    const k = at[i].find((k) => {
      const [a, b] = [islands[i], islands[other(k, i)]];
      return Math.sign(b.x - a.x) === Math.sign(dx) && Math.sign(b.y - a.y) === Math.sign(dy);
    });
    return k ?? -1;
  }

  /** The island and the way at a place on the screen. It's never both. */
  function find(clientX: number, clientY: number) {
    const r = boardEl.getBoundingClientRect();
    const box = boardEl.viewBox.baseVal;
    const px = box.width / r.width;
    const [x, y] = [box.x + (clientX - r.left) * px, box.y + (clientY - r.top) * px];
    const island = islands.findIndex((i) => Math.hypot(i.x - x, i.y - y) < 0.5);
    if (island >= 0) return { island, way: -1 };
    const reach = Math.max(0.45, REACH_PX * px);
    const [board, blocked] = [game.board(), game.blocked()];
    let way = -1;
    let least = Infinity;
    ways.forEach(({ ends }, k) => {
      // One that's crossed is out of reach, apart from taking a mark off it.
      if (blocked.includes(k) && board[k] !== NONE) return;
      const [a, b] = ends.map((i) => islands[i]);
      const away = Math.hypot(x - Math.max(a.x, Math.min(b.x, x)), y - Math.max(a.y, Math.min(b.y, y)));
      // Where two cross, lean toward a bridge, and then toward the one whose middle is closest.
      const score = away + 0.1 * Math.hypot(x - (a.x + b.x) / 2, y - (a.y + b.y) / 2) - (count(board[k]) ? 0.2 : 0);
      if (away <= reach && score < least) {
        least = score;
        way = k;
      }
    });
    return { island: -1, way };
  }

  function endDrag() {
    clearTimeout(hold);
    drag = null;
  }

  boardEl.addEventListener("pointerdown", (e) => {
    if (drag || (e.button !== 0 && e.button !== 2) || !e.isPrimary || game.solved) return;
    boardEl.setPointerCapture(e.pointerId);
    keys = false;
    near = { island: -1, way: -1 };
    const { island, way } = find(e.clientX, e.clientY);
    drag = { id: e.pointerId, island, way, right: e.button === 2, startX: e.clientX, startY: e.clientY, moved: false, held: false, to: -1, what: 0 };
    if (e.button === 0 && way >= 0) {
      hold = window.setTimeout(() => {
        if (!drag) return;
        drag.held = true;
        cycle(way, -1);
        navigator.vibrate?.(8);
      }, LONG_PRESS_MS);
    }
    paint();
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (!drag) {
      const over = e.pointerType === "mouse" && !game.solved ? find(e.clientX, e.clientY) : { island: -1, way: -1 };
      if (keys || over.island !== near.island || over.way !== near.way) {
        keys = false;
        near = over;
        paint();
      }
      return;
    }
    if (e.pointerId !== drag.id || drag.held) return;
    const [dx, dy] = [e.clientX - drag.startX, e.clientY - drag.startY];
    const far = Math.hypot(dx, dy) >= SLIP_PX;
    if (far && !drag.moved) {
      drag.moved = true;
      clearTimeout(hold);
      if (hint || wrong.size) quiet();
    }
    if (!drag.moved) return;
    // Back where it started, there's nothing to let go of.
    const across = Math.abs(dx) > Math.abs(dy);
    let to = -1;
    if (far && drag.island >= 0) to = toward(drag.island, across ? dx : 0, across ? 0 : dy);
    else if (far && drag.way >= 0) {
      const [a, b] = ways[drag.way].ends.map((i) => islands[i]);
      if ((a.y === b.y) === across) to = drag.way;
    }
    // One that's blocked can still be ruled out.
    const what = to >= 0 ? next(to, drag.right) : 0;
    if (to === drag.to && what === drag.what) return;
    drag.to = to;
    drag.what = what;
    paint();
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { way, right, moved, held, to, what } = drag;
    endDrag();
    if (!held && to >= 0) return put(to, what);
    if (!held && !moved && way >= 0) return cycle(way, right ? -1 : 1);
    paint();
  });
  boardEl.addEventListener("pointercancel", () => {
    endDrag();
    paint();
  });
  boardEl.addEventListener("pointerleave", () => {
    if (near.island < 0 && near.way < 0) return;
    near = { island: -1, way: -1 };
    paint();
  });
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".br-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-size], [data-level]");
    if (!t) return;
    for (const part of ["size", "level"] as const) {
      if (t.dataset[part]) {
        pick[part] = Number(t.dataset[part]);
        return paintPick();
      }
    }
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

  /* ---------- Keyboard ---------- */
  /** The island that way: along a way if there is one, or else the closest, not too far aside. */
  function beyond(i: number, [dx, dy]: [number, number]): number {
    const k = toward(i, dx, dy);
    if (k >= 0) return other(k, i);
    let best = i;
    let least = Infinity;
    islands.forEach(({ x, y }, n) => {
      const along = (x - islands[i].x) * dx + (y - islands[i].y) * dy;
      const aside = Math.abs((x - islands[i].x) * dy - (y - islands[i].y) * dx);
      if (along > 0 && along + 2.2 * aside < least) {
        least = along + 2.2 * aside;
        best = n;
      }
    });
    return best;
  }

  /** For screen readers: an island, and what's on each way from it. */
  function describe(i: number): string {
    const board = game.board();
    const { x, y, number } = islands[i];
    const names: [string, number, number][] = [["left", -1, 0], ["right", 1, 0], ["up", 0, -1], ["down", 0, 1]];
    const sides = names.flatMap(([name, dx, dy]) => {
      const k = toward(i, dx, dy);
      return k < 0 ? [] : [`${name} to ${islands[other(k, i)].number}, ${STATES[board[k]]}`];
    });
    return [`${number}, row ${y + 1}, column ${x + 1}, has ${bridgesAt(board, i)}`, ...sides].join("; ");
  }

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

    const move = DIRECTIONS[k];
    if (move) {
      const shown = keys;
      keys = true;
      near = { island: -1, way: -1 };
      if (e.shiftKey) {
        const way = toward(cursor, ...move);
        if (way >= 0 && !e.repeat && !game.solved) {
          if (game.blocked().includes(way) && game.board()[way] !== NONE) inTheWay(way);
          else cycle(way, 1);
        }
      } else {
        // The first press only shows where the cursor is.
        if (shown) cursor = beyond(cursor, move);
        announce(describe(cursor));
      }
      paint();
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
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
    clearTimeout(stopping);
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
