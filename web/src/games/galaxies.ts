import "./galaxies.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, stagger, store } from "../ui";
import { Galaxies, randomSeed } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

/** Short side first. Long boards turn sideways where the screen is wide. */
const SIZES: [number, number][] = [[7, 7], [8, 11], [10, 14]];
const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const WIDE = "(min-width: 760px), (orientation: landscape) and (max-height: 520px)"; // as in galaxies.css

const SAVE_KEY = "dally.galaxies";
const OPTIONS_KEY = "dally.galaxies.options";
const LONG_PRESS_MS = 340;
/** How long what's in the way shows. */
const STOP_MS = 600;
/** How far a press can slip and still be a tap. */
const SLIP_PX = 9;
/** A line's width, and a dot's radius, in squares. */
const LINE = 0.09;
const DOT = 0.17;
/** How close to a dot a drag from it starts, and a click is on it instead of an edge. */
const GRAB = 0.38;
const ON_DOT = 0.22;
/** This close to a corner, a drag is for lines, whatever is in the square. */
const CORNER = 0.28;

const OPTIONS = {
  clashes: { label: "Mark broken rules", on: true },
  auto: { label: "Draw lines automatically", on: false },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Shift+Arrows", "Line on that side"],
  ["Enter", "Pick up a dot, then claim for it"],
  ["Space", "Notes on or off"],
  ["Backspace", "Erase"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
];

// From the Rust core: a square that no dot has, and the reasons for a hint.
const NONE = 255;
const OPPOSITE = 0, BESIDE = 1, REACH = 2, PATH = 3;

interface Hint {
  reason: number;
  square: number;
  dot: number;
  /** The squares that show it. */
  because: number[];
  /** First press says where to look; the second explains. */
  explained: boolean;
}
/** Squares and edges to mark. */
interface Marks {
  squares: number[];
  edges: number[];
}

const DIRECTIONS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

const f2 = (n: number) => n.toFixed(2);

/** A square with rounded corners, this far in from its edges. */
function rounded(x: number, y: number, inset: number, r: number): string {
  const side = f2(1 - 2 * inset - 2 * r);
  const turn = (dx: number, dy: number) => `a${r} ${r} 0 0 1 ${dx} ${dy}`;
  return `M${f2(x + inset + r)} ${f2(y + inset)}h${side}${turn(r, r)}v${side}${turn(-r, r)}h-${side}${turn(-r, -r)}v-${side}${turn(r, -r)}z`;
}
/** The tip of an arrow from the middle of a square toward somewhere else. */
function tick(x: number, y: number, toX: number, toY: number, from = 0.12, to = 0.38): string {
  const far = Math.hypot(toX - x, toY - y);
  const at = (d: number) => `${f2(x + ((toX - x) / far) * d)} ${f2(y + ((toY - y) / far) * d)}`;
  return `M${at(from)}L${at(to)}`;
}

/** The paths that the board is drawn with, from the bottom up. */
const LAYERS = ["claimed", "done", "grid", "tick", "sure", "stop", "line", "bad-line", "cross", "aim", "no", "near", "carry", "no-carry", "from", "key", "because"] as const;
type Layer = (typeof LAYERS)[number];
/** These go over the dots. */
const TOP: Layer[] = ["carry", "no-carry"];

export function mountGalaxies(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;
  const sample = (body: string) => `<svg viewBox="0 0 1 1">${body}</svg>`;

  root.innerHTML = `
    <main class="screen game galaxies">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Galaxies</h1>
        <button class="btn ga-kind" data-act="kind" aria-haspopup="dialog" title="Size and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="ga-play">
        <div class="ga-stage"><svg class="ga-board" role="application" tabindex="0" aria-label="Galaxies board"></svg></div>
        <div class="ga-panel">
          ${messageHtml}
          <div class="ga-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("notes", icons.pencil, "Notes", "Space")}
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
         <ul class="ga-legend">
           <li>${sample(`<path class="ga-claimed" d="${rounded(0, 0, 0.09, 0.16)}"/><circle class="ga-dot" cx=".5" cy=".5" r="${DOT}"/>`)} Claimed</li>
           <li>${sample(`<path class="ga-done" d="M0 0h1v1h-1z"/><circle class="ga-dot done" cx=".5" cy=".5" r="${DOT}"/>`)} Finished</li>
           <li>${sample(`<path class="ga-tick" d="${tick(0.5, 0.5, 3, 0)}${tick(0.5, 0.5, -1, 2)}"/>`)} Notes, toward each dot</li>
           <li><b>Click an edge</b> Line</li>
           <li><b>Drag along edges</b> Lines</li>
           <li><b>Click a dot, or drag from it</b> Claim</li>
           <li><b>Drag back to the dot</b> Clear</li>
           <li><b>Hold, then drag from a dot</b> Note</li>
           <li><b>Right-drag, or drag with Notes on</b> Note</li>
           <li><b>Drag a note off</b> Remove</li>
           <li><b>Hold or right-click</b> Erase</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options ga-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="segmented" role="group" aria-label="Size">${SIZES.map((_, k) => `<button data-size="${k}"></button>`).join("")}</div>
          <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
          <button class="btn primary" data-act="start">Start</button>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends Element = HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".galaxies");
  const boardEl = $<SVGSVGElement>(".ga-board");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.ga-new)");
  const newDialog = $<HTMLDialogElement>(".ga-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, notesBtn, hintBtn, checkBtn, newBtn] = ["undo", "redo", "notes", "hint", "check", "new"].map(button);
  const kindBtn = button("kind");
  const wide = matchMedia(WIDE);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Galaxies;
  let noting = false; // drags from a dot leave notes instead of claiming
  let cursor = -1; // where the arrow keys are, once they're in use
  let held = -1; // the dot that Enter picked up
  /** The note being dragged: its dot, where it's got to, and the square it was in, if any. */
  let carry: { dot: number; x: number; y: number; from: number } | null = null;
  let near = { dot: -1, edge: -1 }; // what's under the mouse
  let stop: number[] = []; // squares in the way of what was just tried
  let stopping: number | undefined;
  let hint: Hint | null = null;
  let wrong: Marks | null = null; // shown by Check

  /** Width and height, for this screen. */
  const shape = (k: number) => (wide.matches ? [...SIZES[k]].reverse() : SIZES[k]);
  const sizeOf = (g: Galaxies) => Math.max(0, SIZES.findIndex(([a, b]) => a * b === g.width * g.height));

  /* ---------- Board ---------- */
  let [w, h] = [0, 0];
  let dots: { x: number; y: number }[] = [];
  let edges: [number, number][] = [];
  /** The edge between two squares. */
  let between = new Map<number, number>();
  let layers = {} as Record<Layer, SVGPathElement>;
  let dotEls: SVGGElement[] = [];
  let winEl!: SVGGElement;

  const X = (c: number) => c % w;
  const Y = (c: number) => Math.floor(c / w);
  const middle = (c: number) => ({ x: X(c) + 0.5, y: Y(c) + 0.5 });
  const on = (x: number, y: number) => x >= 0 && y >= 0 && x < w && y < h;
  const edgeOf = (a: number, b: number) => between.get(Math.min(a, b) * w * h + Math.max(a, b)) ?? -1;
  /** Where a square lands when it's turned halfway around a dot, or -1. */
  function opposite(c: number, i: number): number {
    const [x, y] = [2 * dots[i].x - 1 - X(c), 2 * dots[i].y - 1 - Y(c)];
    return on(x, y) ? y * w + x : -1;
  }
  /** Whether a dot is in the middle of a square, instead of on an edge or a corner. */
  const centered = (i: number) => dots[i].x % 1 !== 0 && dots[i].y % 1 !== 0;
  /** Whether a dot touches a square. */
  const isHome = (c: number, i: number) => Math.abs(X(c) + 0.5 - dots[i].x) < 1 && Math.abs(Y(c) + 0.5 - dots[i].y) < 1;

  function build() {
    [w, h] = [game.width, game.height];
    const d = game.dots(), e = game.edges();
    dots = Array.from({ length: d.length / 2 }, (_, i) => ({ x: d[i * 2] / 2, y: d[i * 2 + 1] / 2 }));
    edges = Array.from({ length: e.length / 2 }, (_, k) => [e[k * 2], e[k * 2 + 1]]);
    between = new Map(edges.map(([a, b], k) => [a * w * h + b, k]));
    const pad = LINE / 2;
    boardEl.setAttribute("viewBox", [-pad, -pad, w + LINE, h + LINE].map(f2).join(" "));
    screen.style.setProperty("--w", f2(w + LINE));
    screen.style.setProperty("--h", f2(h + LINE));
    boardEl.innerHTML = `
      <rect class="ga-space" width="${w}" height="${h}"/>
      ${LAYERS.filter((l) => !TOP.includes(l)).map((l) => `<path class="ga-${l}"/>`).join("")}
      <rect class="ga-edge" width="${w}" height="${h}"/>
      <g class="ga-win"></g>
      ${dots.map(({ x, y }) => `<g class="ga-dot" transform="translate(${x} ${y})"><circle r="${DOT}"/></g>`).join("")}
      ${TOP.map((l) => `<path class="ga-${l}"/>`).join("")}`;
    layers = Object.fromEntries(LAYERS.map((l) => [l, boardEl.querySelector(`.ga-${l}`)!])) as typeof layers;
    dotEls = [...boardEl.querySelectorAll<SVGGElement>(".ga-dot")];
    winEl = boardEl.querySelector(".ga-win")!;
  }

  const whole = (c: number) => `M${X(c)} ${Y(c)}h1v1h-1z`;
  const box = (c: number, inset: number) => rounded(X(c), Y(c), inset, 0.12);
  /** The edge itself, from corner to corner. */
  function edgePath(e: number): string {
    const [a, b] = edges[e];
    return `M${X(b)} ${Y(b)}${b === a + 1 ? "v" : "h"}1`;
  }
  const cross = (c: number) => `M${X(c) + 0.27} ${Y(c) + 0.27}l.46 .46m0 -.46l-.46 .46`;

  /** Claimed squares, joined up with others of the same galaxy and set in from everything else. */
  function blob(squares: number[], owner: Uint8Array): string {
    const inset = 0.09;
    const across = f2(1 - 2 * inset);
    return squares.map((c) => {
      const same = (dx: number, dy: number) => on(X(c) + dx, Y(c) + dy) && owner[c + dy * w + dx] === owner[c];
      const { x, y } = middle(c);
      let d = rounded(X(c), Y(c), inset, 0.16);
      if (same(1, 0)) d += `M${x} ${f2(Y(c) + inset)}h1v${across}h-1z`;
      if (same(0, 1)) d += `M${f2(X(c) + inset)} ${y}h${across}v1h-${across}z`;
      if (same(1, 0) && same(0, 1) && same(1, 1)) d += `M${x} ${y}h1v1h-1z`;
      return d;
    }).join("");
  }

  /** A note's place in its square. It stops short of its dot. */
  function noteAt(c: number, i: number): string {
    const { x, y } = middle(c), to = dots[i];
    const end = Math.min(0.38, Math.hypot(to.x - x, to.y - y) - DOT - 0.05);
    return end > 0 ? tick(x, y, to.x, to.y, end - 0.26, end) : "";
  }

  function paint() {
    const { solved } = game;
    const [claims, owner, lines, finished, flat] = [game.claims(), game.owners(), game.lines(), game.finished(), game.notes()];
    const all = Array.from(owner, (_, c) => c);
    const notes = Array.from({ length: flat.length / 2 }, (_, k) => ({ square: flat[k * 2], dot: flat[k * 2 + 1] }));
    const d = Object.fromEntries(LAYERS.map((l) => [l, ""])) as Record<Layer, string>;
    const done = (c: number) => owner[c] !== NONE && finished[owner[c]] === 1;

    d.claimed = blob(all.filter((c) => claims[c] !== NONE && !done(c)), claims);
    d.done = all.filter(done).map(whole).join("");
    edges.forEach(([a, b], e) => {
      if (lines[e]) d.line += edgePath(e);
      else if (!(done(a) && done(b)) && (claims[a] === NONE || claims[a] !== claims[b])) d.grid += edgePath(e);
    });

    // A claimed square that isn't joined to its dot yet points to it, like a note but heavier.
    const joined = new Set(all.filter((c) => owner[c] !== NONE && isHome(c, owner[c])));
    for (const c of joined) {
      for (const [dx, dy] of Object.values(DIRECTIONS)) {
        const n = c + dy * w + dx;
        if (on(X(c) + dx, Y(c) + dy) && claims[n] === owner[c]) joined.add(n);
      }
    }
    for (const c of all) {
      if (claims[c] === NONE || joined.has(c)) continue;
      const { x, y } = middle(c), to = dots[claims[c]];
      d.sure += tick(x, y, to.x, to.y, 0.08, 0.38);
    }

    // Check's answer stands alone: what breaks a rule isn't always what's wrong.
    const marks = wrong ?? (options.clashes && !solved ? split(game.clashes()) : { squares: [], edges: [] });
    d.cross = marks.squares.map(cross).join("");
    d["bad-line"] = marks.edges.map(edgePath).join("");
    d.stop = stop.map((c) => box(c, 0.05)).join("");

    // From a square, through a dot, to the opposite square.
    const ringed = new Set<number>();
    const through = (c: number, i: number) => {
      const o = opposite(c, i);
      if (o < 0) return;
      const [a, b] = [middle(c), middle(o)];
      d.aim += `M${a.x} ${a.y}L${b.x} ${b.y}${box(o, 0.1)}`;
    };
    if (hint) {
      d.key = box(hint.square, 0.06);
      if (hint.explained) through(hint.square, hint.dot);
      if (hint.explained || hint.reason === PATH) d.because = hint.because.map((c) => box(c, 0.1)).join("");
      if (hint.explained || hint.reason === PATH) ringed.add(hint.dot);
    } else if (!solved) {
      if (held >= 0) {
        ringed.add(held);
        if (!isHome(cursor, held)) {
          through(cursor, held);
          d.aim += box(cursor, 0.1);
        }
      }
      // Where a drag can't go, it still shows, with what's in the way filled in.
      const refuse = (c: number, i: number) => {
        const o = opposite(c, i);
        d.no += box(c, 0.1) + (o >= 0 && o !== c ? box(o, 0.1) : "");
        d.stop += inTheWay(c, i).map((c) => box(c, 0.1)).join("");
      };
      if (drag?.moved && drag.does === "claim") {
        const { dot, trail } = drag;
        ringed.add(dot);
        trail.filter((c) => inTheWay(c, dot).length).forEach((c) => refuse(c, dot));
      }
      if (drag?.held && drag.does === "note") ringed.add(drag.dot);
      if (carry) {
        const { dot, x, y } = carry, to = dots[dot];
        ringed.add(dot);
        const c = dropAt(carry);
        const bad = c >= 0 && !takesNote(c, dot);
        const layer = bad ? "no-carry" : "carry";
        if (Math.hypot(to.x - x, to.y - y) > 0.3) d[layer] = tick(x, y, to.x, to.y, -0.17, 0.17);
        if (c >= 0) {
          const o = opposite(c, dot);
          if (bad) refuse(c, dot);
          else d.aim = box(c, 0.1) + box(o, 0.1);
          if (o >= 0) d[layer] += noteAt(o, dot);
        }
      }
      if (cursor >= 0) d.from = box(cursor, 0.06);
      if (near.edge >= 0) d.near = edgePath(near.edge);
    }

    for (const { square, dot } of notes) {
      // One that's been picked up is with the mouse.
      if (carry && carry.from >= 0 && dot === carry.dot && [carry.from, opposite(carry.from, dot)].includes(square)) continue;
      d.tick += noteAt(square, dot);
    }

    for (const l of LAYERS) layers[l].setAttribute("d", d[l]);
    dotEls.forEach((el, i) => el.setAttribute("class", `ga-dot${finished[i] ? " done" : ""}${ringed.has(i) ? " on" : ""}`));
    if (!solved) winEl.replaceChildren();

    boardEl.classList.toggle("solved", solved);
    boardEl.classList.toggle("busy", hint !== null);
    boardEl.classList.toggle("grab", near.dot >= 0);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = notesBtn.disabled = solved;
    notesBtn.setAttribute("aria-pressed", String(noting));
    newBtn.classList.toggle("primary", solved);
    screen.classList.toggle("left", options.left);
  }

  function split([n, ...rest]: Uint32Array): Marks {
    return { squares: rest.slice(0, n), edges: rest.slice(n) };
  }

  /** Drop whatever was being pointed out. */
  function quiet() {
    hint = null;
    wrong = null;
    say("");
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));
  /** Plays a move's sound, once it's been made. */
  const sounds = moveSounds(() => {
    const { squares, edges } = split(game.clashes());
    return [...squares, ...edges.map((e) => e + w * h)];
  }, () => options.clashes);

  function load(): Galaxies | undefined {
    try {
      const saved = Galaxies.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
      saved?.setAuto(options.auto);
      return saved;
    } catch {
      return undefined;
    }
  }

  function create(k: number, level: number): Galaxies {
    const [x, y] = shape(k);
    return new Galaxies(x, y, level, ...randomSeed());
  }

  function open(next: Galaxies) {
    endDrag();
    game?.free();
    game = next;
    game.setAuto(options.auto);
    cursor = held = -1;
    near = { dot: -1, edge: -1 };
    stop = [];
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
          const old = Galaxies.load(previous);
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
  /** Each galaxy turns halfway around its dot, and looks the same. It spreads from the last move. */
  function celebrate(from: number) {
    const owner = game.owners();
    const at = middle(from);
    winEl.innerHTML = dots.map(({ x, y }, i) => {
      const squares = Array.from(owner, (_, c) => c).filter((c) => owner[c] === i);
      const fill = squares.map((c) => `M${X(c) - x} ${Y(c) - y}h1v1h-1z`).join("");
      const sides = squares.flatMap((c) => Object.values(DIRECTIONS).map(([dx, dy]) => {
        const inside = on(X(c) + dx, Y(c) + dy) && owner[c + dy * w + dx] === i;
        return inside ? "" : `M${X(c) - x + (dx > 0 ? 1 : 0)} ${Y(c) - y + (dy > 0 ? 1 : 0)}${dx ? "v" : "h"}1`;
      }));
      return `<g transform="translate(${x} ${y})"><g class="ga-turn"><path class="ga-done" d="${fill}"/><path class="ga-line" d="${sides.join("")}"/></g></g>`;
    }).join("");
    stagger([...winEl.querySelectorAll<SVGElement>(".ga-turn")], dots.map(({ x, y }) => Math.hypot(x - at.x, y - at.y)));
  }

  /** `from` is a square that changed. */
  function changed(from: number, sound: Sound) {
    quiet();
    clearTimeout(stopping);
    stop = [];
    if (game.solved) {
      cursor = held = -1;
      carry = null;
      near = { dot: -1, edge: -1 };
      celebrate(from);
      say("Solved!");
      play("win");
    }
    paint();
    persist();
    sounds(sound);
  }

  /** Show what's in the way, for a moment. */
  function blocked(squares: number[]) {
    stop = squares;
    clearTimeout(stopping);
    stopping = window.setTimeout(() => {
      stop = [];
      paint();
    }, STOP_MS);
    paint();
  }

  /** What stops a dot from having a square: the square itself, or its opposite. */
  function inTheWay(c: number, i: number): number[] {
    const owner = game.owners();
    const o = opposite(c, i);
    if (o < 0 || (owner[c] !== NONE && owner[c] !== i)) return [c];
    return owner[o] !== NONE && owner[o] !== i ? [o] : [];
  }
  const takesNote = (c: number, i: number) => game.claims()[c] === NONE && !inTheWay(c, i).length;

  function claim(c: number, i: number): boolean {
    if (!game.claim(i, Uint32Array.of(c), false)) return false;
    changed(c, "place");
    return true;
  }

  /** Let go of a square, or take its notes away. */
  function erase(c: number, join = false): boolean {
    if (!game.clear(Uint32Array.of(c), join) && !game.clearNotes(c, join)) return false;
    changed(c, "erase");
    return true;
  }

  /** Let go of everything a dot has. */
  function eraseAll(i: number) {
    const claims = game.claims();
    if (game.clear(Uint32Array.from(claims.keys()).filter((c) => claims[c] === i), false)) changed(squareAt(dots[i].x, dots[i].y), "erase");
  }

  function note(c: number, i: number) {
    if (!game.note(c, i)) {
      const why = inTheWay(c, i);
      return void (why.length && blocked(why));
    }
    changed(c, "note");
    const left = game.notes().some((v, k, all) => k % 2 === 0 && v === c && all[k + 1] === i);
    announce(left ? "Noted" : "Note cleared");
  }

  function line(e: number, to = !game.lines()[e], join = false): boolean {
    const [a, b] = edges[e];
    if (!game.draw(Uint32Array.of(e), to, join)) {
      // Claimed squares have a line between them already, for as long as they're claimed.
      if (!join && game.settled()[e] && game.lines()[e]) blocked([a, b]);
      return false;
    }
    changed(a, to ? "link" : "erase");
    if (cursor >= 0 && !game.solved) announce(to ? "Line" : "No line");
    return true;
  }

  function step(move: () => boolean) {
    if (move()) changed(Math.floor((w * h) / 2), "undo");
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  function toggleNotes() {
    if (game.solved) return;
    noting = !noting;
    paint();
    announce(noting ? "Notes on" : "Notes off");
  }

  /* ---------- Help ---------- */
  function check() {
    if (game.solved) return;
    quiet();
    const found = split(game.mistakes());
    // A square's opposite is wrong along with it, and they were claimed as one.
    const count = found.squares.length / 2 + found.edges.length;
    if (!count) {
      say("No mistakes");
    } else {
      wrong = found;
      say(count === 1 ? "1 mistake" : `${count} mistakes`, {
        label: "Clear",
        run: () => {
          if (game.clearMistakes()) changed(0, "erase");
        },
      });
    }
    paint();
  }

  /** What to look for. The board shows where. */
  function nudge({ reason }: Hint): string {
    if (reason === OPPOSITE) return "One square and its opposites";
    if (reason === BESIDE) return "One square and what's beside it";
    if (reason === REACH) return "What can reach one square";
    return reason === PATH ? "A galaxy in two pieces" : "Try each dot for one square";
  }

  function explain({ reason, because }: Hint): string {
    if (reason === OPPOSITE) return "No other dot has a free opposite";
    if (reason === BESIDE) return "No other galaxy has a way in";
    if (reason === REACH) return "No other galaxy can reach it";
    if (reason === PATH) return "Only way to join them";
    return because.length === 1 ? "Any other dot leaves this square out" : "Any other dot leaves one of these out";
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
      // With the squares around the dot, so that it's clear which one it's for.
      const { square, dot } = hint;
      const own = Array.from({ length: w * h }, (_, c) => c).filter((c) => isHome(c, dot));
      if (game.claim(dot, Uint32Array.of(square, ...own), false)) changed(square, "place");
      return;
    }
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: "Claim", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    const found = game.hint();
    if (!found) {
      // Nothing sound follows from a mistake, so that comes first.
      say("Mistake on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [reason, square, dot, ...because] = found;
    hint = { reason, square, dot, because, explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  // A click draws a line on the closest edge, and a drag draws along them. On a dot in the middle
  // of a square, a click claims the square. A drag from a dot claims what it passes, and backing
  // up takes that back. One from a claimed square lets go of what it passes. The right button, or
  // either with Notes on, does the same with notes: from a dot, it brings one, and from a square,
  // it moves one or takes it away. Holding a dot before dragging from it brings one too. Anywhere
  // else, the right button erases, as does a hold.
  interface Drag {
    id: number;
    /** The square it started on, and the dot, or -1. */
    square: number;
    dot: number;
    does: "line" | "claim" | "release" | "note" | "erase";
    startX: number;
    startY: number;
    /** Where it's got to, on the board. */
    x: number;
    y: number;
    moved: boolean;
    held: boolean;
    /** The squares it went through to get here, for claiming. */
    trail: number[];
    /** It has changed something, so the rest is part of the same move. */
    made: boolean;
    /** The corner it's at, and whether it's drawing lines or taking them away. */
    corner: [number, number];
    draws: boolean | null;
  }
  let drag: Drag | null = null;
  let hold: number | undefined;

  function locate(clientX: number, clientY: number) {
    const r = boardEl.getBoundingClientRect();
    const px = (w + LINE) / r.width;
    return { x: (clientX - r.left) * px - LINE / 2, y: (clientY - r.top) * px - LINE / 2 };
  }
  const squareAt = (x: number, y: number) => (on(Math.floor(x), Math.floor(y)) ? Math.floor(y) * w + Math.floor(x) : -1);

  /** The closest edge inside the board. */
  function edgeAt(x: number, y: number): number {
    const [cx, cy] = [Math.max(0, Math.min(w - 1, Math.floor(x))), Math.max(0, Math.min(h - 1, Math.floor(y)))];
    const c = cy * w + cx;
    const [fx, fy] = [x - cx, y - cy];
    const sides: [number, number][] = [[fx, edgeOf(c, cx ? c - 1 : c)], [1 - fx, edgeOf(c, cx < w - 1 ? c + 1 : c)], [fy, edgeOf(c, c - w)], [1 - fy, edgeOf(c, c + w)]];
    return sides.filter(([, e]) => e >= 0).sort((a, b) => a[0] - b[0])[0][1];
  }
  const dotAt = (x: number, y: number, within: number) => dots.findIndex((d) => Math.hypot(d.x - x, d.y - y) < within);

  function endDrag() {
    clearTimeout(hold);
    drag = null;
    carry = null;
  }

  /** Points close together on the way to a place. */
  function way(drag: Drag, x: number, y: number): { x: number; y: number }[] {
    const steps = Math.ceil(Math.hypot(x - drag.x, y - drag.y) / 0.1) || 1;
    return Array.from({ length: steps }, (_, k) => ({ x: drag.x + ((x - drag.x) * (k + 1)) / steps, y: drag.y + ((y - drag.y) * (k + 1)) / steps }));
  }
  /** Every square on the way, apart from the one it's in. */
  function passed(drag: Drag, x: number, y: number): number[] {
    const out = [squareAt(drag.x, drag.y)];
    for (const at of way(drag, x, y)) {
      const c = squareAt(at.x, at.y);
      if (c >= 0 && c !== out[out.length - 1]) out.push(c);
    }
    return out.slice(1);
  }

  /** Claim every square on the way, and take back the last ones when it backs up. */
  function fill(drag: Drag, x: number, y: number) {
    const { trail, dot } = drag;
    for (const at of way(drag, x, y)) {
      // It starts over at the dot, so only the way that it's dragged from there counts.
      if (dotAt(at.x, at.y, ON_DOT) === dot) trail.length = 0;
      else {
        const c = squareAt(at.x, at.y);
        if (c < 0 || c === trail[trail.length - 1]) continue;
        if (c === trail[trail.length - 2]) trail.pop();
        else trail.push(c);
      }
    }
    const had = game.claims();
    drag.made = game.claim(dot, Uint32Array.from(trail), drag.made);
    const has = game.claims();
    if (has.every((i, c) => i === had[c])) return;
    const count = (owner: Uint8Array) => owner.filter((i) => i === dot).length;
    changed(trail[trail.length - 1] ?? drag.square, count(has) > count(had) ? "place" : "erase");
  }

  /** Let go of every square of this galaxy on the way. */
  function release(drag: Drag, x: number, y: number) {
    for (const c of [...(drag.made ? [] : [drag.square]), ...passed(drag, x, y)]) {
      if (game.claims()[c] === drag.dot) drag.made = erase(c, drag.made) || drag.made;
    }
  }

  /** Erase every square on the way. */
  function wipe(drag: Drag, x: number, y: number) {
    for (const c of passed(drag, x, y)) drag.made = erase(c, drag.made) || drag.made;
  }

  /** Where a note is headed, whether or not it can go there, or -1. Back at its dot, it's taken away. */
  function dropAt({ dot, x, y, from }: NonNullable<typeof carry>): number {
    const c = squareAt(x, y);
    return c < 0 || c === opposite(c, dot) || dotAt(x, y, ON_DOT) === dot || (from >= 0 && isHome(c, dot)) ? -1 : c;
  }

  function drop(to: NonNullable<typeof carry>) {
    const { dot, from } = to;
    const c = dropAt(to);
    const fits = c >= 0 && takesNote(c, dot);
    if (from < 0) {
      if (fits) note(c, dot);
    } else if (c !== from && game.moveNote(from, fits ? c : w * h, dot)) {
      changed(from, fits ? "note" : "erase");
      announce(fits ? "Note moved" : "Note cleared");
    }
  }

  /** The dot of the note in a square that's closest to a place, or -1. */
  function noteNear(c: number, x: number, y: number): number {
    const flat = game.notes(), at = middle(c);
    let [best, closest] = [-1, Infinity];
    for (let k = 0; k < flat.length; k += 2) {
      if (flat[k] !== c) continue;
      const to = dots[flat[k + 1]], far = Math.hypot(to.x - at.x, to.y - at.y);
      const away = Math.hypot(at.x + ((to.x - at.x) / far) * 0.25 - x, at.y + ((to.y - at.y) / far) * 0.25 - y);
      if (away < closest) [best, closest] = [flat[k + 1], away];
    }
    return best;
  }

  /** What a drag from here would do, and the dot it's for. */
  function dragFrom(square: number, x: number, y: number, right: boolean): Pick<Drag, "does" | "dot"> {
    const dot = dotAt(x, y, GRAB);
    if (dot >= 0) return { does: noting !== right ? "note" : "claim", dot };
    const corner = Math.hypot(x - Math.round(x), y - Math.round(y)) < CORNER;
    if (square >= 0 && (right || !corner)) {
      const owner = game.claims()[square];
      if (owner !== NONE) return { does: "release", dot: owner };
      const near = right || noting ? noteNear(square, x, y) : -1;
      if (near >= 0) return { does: "note", dot: near };
    }
    return { does: right ? "erase" : "line", dot: -1 };
  }

  /** Draw along the edges between the last corner and the one closest to a place. */
  function trace(drag: Drag, x: number, y: number) {
    for (;;) {
      const [cx, cy] = drag.corner;
      const [dx, dy] = [x - cx, y - cy];
      const across = Math.abs(dx) > Math.abs(dy);
      // Most of the way there, so that it doesn't turn too soon.
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 0.6 || game.solved) return;
      const to: [number, number] = across ? [cx + Math.sign(dx), cy] : [cx, cy + Math.sign(dy)];
      if (to[0] < 0 || to[1] < 0 || to[0] > w || to[1] > h) return;
      const [left, top] = [Math.min(cx, to[0]), Math.min(cy, to[1])];
      const c = top * w + left;
      const e = across ? (cy > 0 && cy < h ? edgeOf(c - w, c) : -1) : cx > 0 && cx < w ? edgeOf(c - 1, c) : -1;
      drag.corner = to;
      if (e < 0) continue;
      drag.draws ??= !game.lines()[e];
      drag.made = line(e, drag.draws, drag.made) || drag.made;
    }
  }

  boardEl.addEventListener("pointerdown", (e) => {
    if (drag || (e.button !== 0 && e.button !== 2) || !e.isPrimary || game.solved) return;
    boardEl.setPointerCapture(e.pointerId);
    cursor = held = -1;
    near = { dot: -1, edge: -1 };
    const { x, y } = locate(e.clientX, e.clientY);
    const square = squareAt(x, y);
    const right = e.button === 2;
    drag = {
      id: e.pointerId, square, ...dragFrom(square, x, y, right), trail: dotAt(x, y, ON_DOT) < 0 ? [square] : [],
      startX: e.clientX, startY: e.clientY, x, y, moved: false, held: false, made: false,
      corner: [Math.max(0, Math.min(w, Math.round(x))), Math.max(0, Math.min(h, Math.round(y)))], draws: null,
    };
    if (!right) {
      hold = window.setTimeout(() => {
        if (!drag || square < 0) return;
        navigator.vibrate?.(8);
        // Where there's something to drag, it only erases once it's let go. Until then, it can
        // still be dragged, and from a dot, that brings a note.
        drag.held = true;
        if (drag.does === "claim") drag.does = "note";
        if (drag.does !== "line") return paint();
        drag.does = "erase";
        drag.moved = true;
        drag.made = erase(square);
      }, LONG_PRESS_MS);
    }
    paint();
  });
  boardEl.addEventListener("pointermove", (e) => {
    const { x, y } = locate(e.clientX, e.clientY);
    if (!drag) {
      const over = { dot: -1, edge: -1 };
      if (e.pointerType === "mouse" && !game.solved) {
        over.dot = dotAt(x, y, ON_DOT);
        const edge = over.dot < 0 ? edgeAt(x, y) : -1;
        if (edge >= 0 && !game.settled()[edge]) over.edge = edge;
      }
      if (over.dot !== near.dot || over.edge !== near.edge) {
        near = over;
        paint();
      }
      return;
    }
    if (e.pointerId !== drag.id) return;
    if (!drag.moved) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < SLIP_PX) return;
      drag.moved = true;
      clearTimeout(hold);
      quiet();
      if (drag.does === "erase" && drag.square >= 0) drag.made = erase(drag.square);
      // Whether it's from a dot, or from a square that had it already.
      if (drag.does === "note") carry = { dot: drag.dot, x, y, from: dotAt(drag.x, drag.y, GRAB) === drag.dot ? -1 : drag.square };
    }
    if (drag.does === "line") trace(drag, x, y);
    else if (drag.does === "claim") fill(drag, x, y);
    else if (drag.does === "release") release(drag, x, y);
    else if (drag.does === "erase") wipe(drag, x, y);
    else if (carry) carry = { ...carry, x, y };
    if (drag.does !== "line") paint();
    drag.x = x;
    drag.y = y;
    if (game.solved) endDrag();
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { square, moved, held, does } = drag;
    const note = carry;
    const { x, y } = locate(e.clientX, e.clientY);
    const right = e.button === 2;
    endDrag();
    if (moved) {
      if (note) drop({ ...note, x, y });
    } else if (right || held) {
      const dot = dotAt(x, y, GRAB);
      if (dot >= 0) eraseAll(dot);
      else if (square >= 0) erase(square);
    } else {
      const dot = dotAt(x, y, ON_DOT);
      if (dot < 0) line(edgeAt(x, y));
      // One on an edge or a corner touches more than one square, so it isn't clear which.
      else if (does === "claim" && centered(dot)) claim(square, dot);
    }
    paint();
  });
  boardEl.addEventListener("pointercancel", () => {
    endDrag();
    paint();
  });
  boardEl.addEventListener("pointerleave", () => {
    if (near.dot < 0 && near.edge < 0) return;
    near = { dot: -1, edge: -1 };
    paint();
  });
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());
  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".ga-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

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
      case "notes": toggleNotes(); break;
      case "hint": nextHint(); break;
      case "check": check(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        if (game.restart()) changed(0, "undo");
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, (name) => {
    if (name === "auto") {
      const { solved } = game;
      game.setAuto(options.auto);
      // The last lines can be what finishes it.
      if (game.solved && !solved) return changed(0, "link");
      sounds();
    }
    paint();
  });

  /* ---------- Keyboard ---------- */
  /** For screen readers: a square, what it is, and the dots noted for it. */
  function describe(c: number): string {
    const owner = game.owners()[c];
    const where = (i: number) => `row ${dots[i].y + 0.5}, column ${dots[i].x + 0.5}`;
    const at = `Row ${Y(c) + 1}, column ${X(c) + 1}`;
    if (owner !== NONE) return `${at}, ${isHome(c, owner) ? "dot" : `claimed for the dot at ${where(owner)}`}${game.finished()[owner] ? ", finished" : ""}`;
    const flat = game.notes();
    const noted = dots.map((_, i) => i).filter((i) => flat.some((v, k) => k % 2 === 0 && v === c && flat[k + 1] === i));
    return [`${at}, empty`, ...noted.map((i) => `noted for the dot at ${where(i)}`)].join("; ");
  }

  /** Pick up the dot at the cursor or put it down, or else claim or note this square for it. */
  function pressEnter() {
    const i = dots.findIndex((_, i) => isHome(cursor, i));
    if (i >= 0) {
      // Pressing it again claims this square, if it hasn't yet, and then lets go.
      if (held === i && !noting && claim(cursor, i)) return void (!game.solved && announce("Claimed"));
      held = held === i ? -1 : i;
      announce(held < 0 ? "Dot let go" : "Dot picked up");
      return paint();
    }
    if (held < 0) return;
    if (noting) return note(cursor, held);
    const why = inTheWay(cursor, held);
    if (why.length) blocked(why);
    else if (claim(cursor, held) && !game.solved) announce("Claimed");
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
    if (move && !game.solved) {
      if (hint || wrong) quiet();
      // The first press only shows where it is.
      const shown = cursor >= 0;
      if (!shown) cursor = 0;
      const [x, y] = [X(cursor) + move[0], Y(cursor) + move[1]];
      const to = on(x, y) ? y * w + x : -1;
      if (e.shiftKey) {
        if (to >= 0 && !e.repeat) line(edgeOf(cursor, to));
      } else {
        if (shown && to >= 0) cursor = to;
        announce(describe(cursor));
      }
      paint();
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case "u": undo(); break;
      case "r": redo(); break;
      case " ": toggleNotes(); break;
      case "Enter":
        if (cursor < 0 || game.solved) return;
        pressEnter();
        break;
      case "h": nextHint(); break;
      case "c": check(); break;
      case "n": newGame(); break;
      case "Backspace":
      case "Delete":
        if (cursor >= 0) erase(cursor);
        break;
      case "Escape":
        if (say.dismiss()) break;
        quiet();
        // First let go of the dot, then put the cursor away.
        if (held >= 0) held = -1;
        else cursor = -1;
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
