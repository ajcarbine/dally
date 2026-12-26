import "./loopy.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, stagger, store } from "../ui";
import { Loopy, randomSeed } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

/** Board types, in the order of the Rust core's codes. */
const KINDS = [
  "Squares", "Triangular", "Honeycomb", "Snub-square", "Cairo", "Great-hexagonal", "Octagonal", "Kites", "Floret",
  "Dodecagonal", "Great-dodecagonal", "Penrose kites", "Penrose rhombs", "Great-great-dodecagonal", "Kagome",
  "Compass-dodecagonal", "Hats", "Spectres",
];
const SIZES = ["Small", "Regular", "Large"]; // "Medium" is a level
const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core
const WIDE = "(min-width: 760px), (orientation: landscape) and (max-height: 520px)"; // as in loopy.css

const SAVE_KEY = "dally.loopy";
const OPTIONS_KEY = "dally.loopy.options";
const LONG_PRESS_MS = 340;
/** Taps on one edge closer together than this are one move. */
const TAPS_MS = 1000;
/** How far from an edge a tap still counts, on a screen where edges are short. */
const REACH_PX = 22;
/** How far a press can slip and still be a tap. */
const SLIP_PX = 9;

const OPTIONS = {
  clashes: { label: "Mark broken rules", on: true },
  done: { label: "Dim finished numbers", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Space / Shift+Space", "Next / previous state"],
  ["L / X", "Line / rule out"],
  ["Backspace", "Clear"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
];

// From the Rust core: what an edge is, and the reasons for a hint.
const OPEN = 0, LINE = 1, NONE = 2;
const STATES = ["undecided", "line", "ruled out"];
const NUMBER = 0, DOT = 1, LOOP = 2, CELL = 3, PAIR = 4, SIDE = 5;
const BLANK = 255;

interface Hint {
  reason: number;
  /** `LINE` or `NONE`, for every edge in it. */
  what: number;
  /** The dot it's about, or -1. */
  dot: number;
  edges: Uint32Array;
  /** Those it follows from. */
  faces: Set<number>;
  /** First press says where to look; the second explains. */
  explained: boolean;
}

interface Edge {
  dots: [number, number];
  faces: [number, number];
  /** Its ends and its middle. */
  ax: number; ay: number; bx: number; by: number; x: number; y: number;
  length: number;
}

const f2 = (n: number) => n.toFixed(3);

/** A type's pattern, cropped to fill a square. */
function picture(kind: number): string {
  const p = Loopy.picture(kind);
  const xs = p.filter((_, i) => i % 2 === 0), ys = p.filter((_, i) => i % 2 === 1);
  const range = (v: Float32Array) => [Math.min(...v), Math.max(...v)];
  const [[x0, x1], [y0, y1]] = [range(xs), range(ys)];
  const side = Math.min(x1 - x0, y1 - y0) * 0.6;
  let d = "";
  for (let i = 0; i < p.length; i += 4) d += `M${f2(p[i])} ${f2(p[i + 1])}L${f2(p[i + 2])} ${f2(p[i + 3])}`;
  return `<svg class="lp-picture" viewBox="${f2((x0 + x1 - side) / 2)} ${f2((y0 + y1 - side) / 2)} ${f2(side)} ${f2(side)}" aria-hidden="true"><path d="${d}"/></svg>`;
}

export function mountLoopy(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;
  const pictures = KINDS.map((_, k) => picture(k));
  const ends = `<circle class="lp-dot" cx="-.5" r=".062"/><circle class="lp-dot" cx=".5" r=".062"/>`;

  root.innerHTML = `
    <main class="screen game loopy">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Loopy</h1>
        <button class="btn lp-kind" data-act="kind" aria-haspopup="dialog" title="Board type, size, and level"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="lp-play">
        <div class="lp-stage"><svg class="lp-board" role="application" tabindex="0" aria-label="Loopy board"></svg></div>
        <div class="lp-panel">
          ${messageHtml}
          <div class="lp-tools">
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
         <ul class="lp-legend">
           <li><svg viewBox="-.6 -.3 1.2 .6">${edgeHtml("", -0.5, 0, 0.5, 0)}${ends}</svg> Undecided</li>
           <li><svg viewBox="-.6 -.3 1.2 .6">${edgeHtml("line", -0.5, 0, 0.5, 0)}</svg> Line</li>
           <li><svg viewBox="-.6 -.3 1.2 .6">${edgeHtml("none", -0.5, 0, 0.5, 0)}${ends}</svg> Ruled out</li>
           <li><b>Tap</b> Line, ruled out, undecided</li>
           <li><b>Hold or right-click</b> Ruled out, line, undecided</li>
           <li><b>Drag</b> Several lines, or clear them</li>
           <li><b>Right-drag</b> Rule out several</li>
         </ul>`,
        KEYS,
      )}
      <dialog class="options lp-new" aria-label="New puzzle">
        <div class="options-sheet">
          <header><h2>New puzzle</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
          <div class="lp-kinds" role="group" aria-label="Board type">
            ${KINDS.map((name, k) => `<button data-kind="${k}">${pictures[k]}<span>${name}</span></button>`).join("")}
          </div>
          <div class="lp-choices">
            <div class="segmented" role="group" aria-label="Size">${SIZES.map((s, k) => `<button data-size="${k}">${s}</button>`).join("")}</div>
            <div class="segmented" role="group" aria-label="Level">${LEVELS.map((l, k) => `<button data-level="${k}">${l}</button>`).join("")}</div>
            <button class="btn primary" data-act="start">Start</button>
          </div>
        </div>
      </dialog>
    </main>`;

  const $ = <T extends Element = HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".loopy");
  const boardEl = $<SVGSVGElement>(".lp-board");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options:not(.lp-new)");
  const newDialog = $<HTMLDialogElement>(".lp-new");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, checkBtn, newBtn] = ["undo", "redo", "hint", "check", "new"].map(button);
  const kindBtn = button("kind");
  const wide = matchMedia(WIDE);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Loopy;
  let cursor = 0; // the edge the arrow keys are on
  let keys = false; // show the cursor only while the keyboard is in use
  let near = -1; // the edge under the mouse
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /* ---------- Board ---------- */
  let dots: Float32Array = new Float32Array();
  let edges: Edge[] = [];
  /** The edges at each dot. */
  let ways: number[][] = [];
  let faceEdges: number[][] = [];
  let clues: Uint8Array = new Uint8Array();
  let middles: Float32Array = new Float32Array();
  let edgeEls: SVGElement[] = [], faceEls: SVGElement[] = [], clueEls: (SVGElement | null)[] = [], dotEls: SVGElement[] = [];

  function build() {
    dots = game.dots();
    clues = game.clues();
    middles = game.middles();
    const e = game.edges();
    ways = Array.from({ length: dots.length / 2 }, () => []);
    faceEdges = Array.from({ length: clues.length }, () => []);
    edges = Array.from({ length: e.length / 4 }, (_, i) => {
      const [a, b, f, g] = e.subarray(i * 4, i * 4 + 4);
      ways[a].push(i);
      ways[b].push(i);
      for (const face of [f, g]) faceEdges[face]?.push(i); // off the board has no list
      const [ax, ay, bx, by] = [dots[a * 2], dots[a * 2 + 1], dots[b * 2], dots[b * 2 + 1]];
      return { dots: [a, b], faces: [f, g], ax, ay, bx, by, x: (ax + bx) / 2, y: (ay + by) / 2, length: Math.hypot(bx - ax, by - ay) };
    });

    const xs = dots.filter((_, i) => i % 2 === 0), ys = dots.filter((_, i) => i % 2 === 1);
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    // Heavier on boards so big that it would all be thin on a phone.
    const u = Math.max(1, Math.min(1.45, Math.min(right - left, bottom - top) / 12));
    const pad = 0.22 * u; // room for the thickest line, and for the marks around a dot
    const [w, h] = [right - left + 2 * pad, bottom - top + 2 * pad];
    boardEl.setAttribute("viewBox", [left - pad, top - pad, w, h].map(f2).join(" "));
    for (const [name, value] of Object.entries({ w, h, u })) screen.style.setProperty(`--${name}`, f2(value));

    const faces = game.faces();
    let html = "";
    for (let i = 0; i < faces.length; i += faces[i] + 1) {
      const corners = [...faces.subarray(i + 1, i + 1 + faces[i])].map((d) => `${f2(dots[d * 2])},${f2(dots[d * 2 + 1])}`);
      html += `<polygon class="lp-face" points="${corners.join(" ")}"/>`;
    }
    edges.forEach((e) => (html += edgeHtml("", e.ax, e.ay, e.bx, e.by)));
    ways.forEach((_, d) => (html += `<circle class="lp-dot" cx="${f2(dots[d * 2])}" cy="${f2(dots[d * 2 + 1])}" r="${f2(0.062 * u)}"/>`));
    clues.forEach((clue, f) => {
      if (clue === BLANK) return;
      const [x, y, room] = middles.subarray(f * 3, f * 3 + 3);
      // As big as fits, up to a point.
      const size = Math.min(room * 1.7, 0.64 * u);
      html += `<g class="lp-clue" data-face="${f}" transform="translate(${f2(x)} ${f2(y)})"><text y="${f2(size * 0.355)}" font-size="${f2(size)}">${clue}</text></g>`;
    });

    boardEl.innerHTML = html;
    edgeEls = [...boardEl.querySelectorAll<SVGElement>(".lp-edge")];
    faceEls = [...boardEl.querySelectorAll<SVGElement>(".lp-face")];
    dotEls = [...boardEl.querySelectorAll<SVGElement>(".lp-dot")];
    clueEls = Array.from({ length: clues.length }, () => null);
    boardEl.querySelectorAll<SVGElement>(".lp-clue").forEach((el) => (clueEls[Number(el.dataset.face)] = el));
  }

  function clashes(): { faces: Set<number>; dots: Set<number>; edges: Set<number> } {
    const c = game.clashes();
    const at = c[0] + 1;
    return { faces: new Set(c.subarray(1, at)), dots: new Set(c.subarray(at + 1, at + 1 + c[at])), edges: new Set(c.subarray(at + 1 + c[at])) };
  }

  /** Left alone if it's the same, so nothing on it starts again. */
  function setClass(el: Element, cls: string) {
    if (el.getAttribute("class") !== cls) el.setAttribute("class", cls);
  }

  function paint() {
    const board = game.board();
    // Edges a drag has gone along show what letting go would do.
    if (drag) for (const e of drag.edges) board[e] = drag.what;
    const { solved } = game;
    // Check's answer stands alone: an edge that breaks a rule isn't always the wrong one.
    const bad = options.clashes && !drag?.edges.length && !wrong.size && !solved ? clashes() : null;
    const keyed = new Set(hint?.edges);
    const explained = hint?.explained ? hint : null;

    edgeEls.forEach((el, e) => {
      const what = explained && keyed.has(e) ? explained.what : board[e];
      let cls = "lp-edge";
      if (what === LINE) cls += " line";
      if (what === NONE) cls += " none";
      if (wrong.has(e) || bad?.edges.has(e)) cls += " bad";
      if (keyed.has(e)) cls += " key";
      if (e === near && !solved) cls += " near";
      if (keys && !solved && e === cursor) cls += " cursor";
      setClass(el, cls);
    });
    faceEls.forEach((el, f) => setClass(el, `lp-face${explained?.faces.has(f) ? " key" : ""}`));
    const red = (e: number) => board[e] === LINE && (wrong.has(e) || bad?.edges.has(e));
    dotEls.forEach((el, d) => {
      let cls = "lp-dot";
      if (ways[d].some((e) => board[e] === LINE)) cls += ways[d].some(red) ? " on red" : " on"; // part of the line
      if (bad?.dots.has(d)) cls += " bad";
      if (explained?.dot === d) cls += " key";
      setClass(el, cls);
    });
    clueEls.forEach((el, f) => {
      if (!el) return;
      const lines = faceEdges[f].filter((e) => board[e] === LINE).length;
      let cls = "lp-clue";
      if (bad?.faces.has(f)) cls += " bad";
      else if (explained?.faces.size ? !explained.faces.has(f) : options.done && !hint && lines === clues[f]) cls += " dim";
      setClass(el, cls);
    });

    boardEl.classList.toggle("solved", solved);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = checkBtn.disabled = solved;
    newBtn.classList.toggle("primary", solved);
    screen.classList.toggle("left", options.left);
  }

  function paintKind() {
    kindBtn.innerHTML = `${pictures[game.kind]}<span>${KINDS[game.kind]} <span>${SIZES[game.size]}, ${LEVELS[game.level].toLowerCase()}</span></span>${icons.back}`;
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
    const { faces, dots, edges } = clashes();
    return [...faces, ...[...dots].map((d) => d + 1e4), ...[...edges].map((e) => e + 2e4)];
  }, () => options.clashes);

  function load(): Loopy | undefined {
    try {
      return Loopy.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  const create = (kind: number, size: number, level: number) => new Loopy(kind, size, !wide.matches, level, ...randomSeed());

  function open(next: Loopy) {
    endDrag();
    game?.free();
    game = next;
    cursor = 0;
    near = -1;
    lastTap = null;
    quiet();
    build();
    paintKind();
    paint();
    persist();
    sounds();
  }

  function newGame(kind = game.kind, size = game.size, level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.solved ? game.save() : null;
    open(create(kind, size, level));
    if (previous) {
      announce("New puzzle");
      say("", {
        label: "Restore last puzzle",
        run: () => {
          const old = Loopy.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- New puzzle ---------- */
  let pick = { kind: 0, size: 0, level: 0 };

  function paintPick() {
    for (const part of ["kind", "size", "level"] as const) {
      newDialog.querySelectorAll<HTMLElement>(`[data-${part}]`).forEach((b, k) => b.setAttribute("aria-pressed", String(k === pick[part])));
    }
  }

  function choose() {
    pick = { kind: game.kind, size: game.size, level: game.level };
    paintPick();
    newDialog.showModal();
    newDialog.querySelector(`[data-kind="${pick.kind}"]`)!.scrollIntoView({ block: "nearest" });
  }

  /* ---------- Moves ---------- */
  /** Fill in the loop, starting from the edge drawn last. */
  function celebrate(from: number) {
    const board = game.board();
    // Everything that can be reached from off the board without crossing the loop is outside.
    const outside = new Set([clues.length]);
    for (let grew = true; grew; ) {
      grew = false;
      edges.forEach(({ faces: [f, g] }, e) => {
        if (board[e] === LINE || outside.has(f) === outside.has(g)) return;
        outside.add(f).add(g);
        grew = true;
      });
    }
    const { x, y } = edges[from];
    stagger(faceEls, faceEls.map((_, f) => Math.hypot(middles[f * 3] - x, middles[f * 3 + 1] - y)));
    faceEls.forEach((el, f) => el.toggleAttribute("data-inside", !outside.has(f)));
  }

  /** `at` is the edge that changed, or one of them. */
  function changed(at: number, sound: Sound) {
    quiet();
    if (game.solved) {
      celebrate(at);
      say("Solved!");
      play("win");
    }
    paint();
    persist();
    sounds(sound);
  }

  const soundOf = (what: number): Sound => (what === LINE ? "link" : what === NONE ? "note" : "erase");
  let lastTap: { edge: number; at: number } | null = null;

  function put(e: number, what: number) {
    if (game.solved) return;
    // Ruling out takes two taps, but only one undo.
    const now = performance.now();
    const again = lastTap?.edge === e && now - lastTap.at < TAPS_MS;
    const before = game.board()[e];
    // Back where it started, there's no move left for the next tap to be part of.
    const moved = again ? game.refill(Uint32Array.of(e), what) : game.fill(Uint32Array.of(e), what);
    if (before === what) return;
    lastTap = moved ? { edge: e, at: now } : null;
    changed(e, soundOf(what));
    if (keys && !game.solved) announce(STATES[what]);
  }

  /** Line, cross, and back to undecided, either way around. */
  const cycle = (e: number, by: 1 | -1) => put(e, (game.board()[e] + by + 3) % 3);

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
      say(wrong.size === 1 ? "1 wrong edge" : `${wrong.size} wrong edges`, {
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
    if (reason === NUMBER) return "One number";
    if (reason === DOT) return "Where edges meet";
    if (reason === LOOP) return "One loop";
    if (reason === CELL) return "Around one number";
    if (reason === PAIR) return "Numbers close together";
    return reason === SIDE ? "Inside and outside the loop" : "Several numbers together";
  }

  function explain({ reason, what, dot, faces }: Hint): string {
    const clue = clues[[...faces][0]];
    if (reason === NUMBER) return what === LINE ? `The ${clue} needs every edge left` : clue ? `The ${clue} has all its lines` : "A 0 has no lines";
    if (reason === DOT) {
      if (what === LINE) return "Only way on";
      const board = game.board();
      return ways[dot].some((e) => board[e] === LINE) ? "The loop can't branch" : "Dead end";
    }
    if (reason === LOOP) return "Closes the loop too soon";
    if (reason === SIDE) return what === LINE ? "One side is inside the loop, the other outside" : "Both sides are inside the loop, or both outside";
    if (faces.size === 1) return `Otherwise the ${clue} can't be finished`;
    return faces.size ? "Otherwise these numbers can't all be finished" : "Otherwise the loop can't be finished";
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
      const { edges, what } = hint;
      lastTap = null;
      if (game.fill(edges, what)) changed(edges[0], soundOf(what));
      return;
    }
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: hint.what === LINE ? "Draw" : "Rule out", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    const found = game.hint();
    if (!found) {
      // Nothing sound follows from a wrong edge, so that comes first.
      say("Wrong edge on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [reason, what, dot, n] = found;
    hint = { reason, what, dot: dot - 1, edges: found.slice(4, 4 + n), faces: new Set(found.subarray(4 + n)), explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  // A press that stays put steps its edge through line, ruled out, and undecided. One that moves
  // draws along the edges it follows, from dot to dot, and goes back over them to take them away.
  // If the first is already a line, it clears them instead. The right button rules edges out the
  // same way.
  interface Drag {
    id: number;
    edge: number;
    right: boolean;
    /** Where it started, on the screen, and where it's got to, on the board. */
    startX: number; startY: number; x: number; y: number;
    moved: boolean;
    held: boolean;
    /** The dots it has been through, and the edges between them. */
    trail: number[];
    edges: number[];
    what: number;
  }
  let drag: Drag | null = null;
  let hold: number | undefined;

  /** From the screen to the board. `px` is how long a pixel is there. */
  function locate(clientX: number, clientY: number) {
    const r = boardEl.getBoundingClientRect();
    const box = boardEl.viewBox.baseVal;
    const px = box.width / r.width;
    return { x: box.x + (clientX - r.left) * px, y: box.y + (clientY - r.top) * px, px };
  }

  function edgeAt(clientX: number, clientY: number): number {
    const { x, y, px } = locate(clientX, clientY);
    let best = -1;
    let least = Math.max(0.42, REACH_PX * px);
    edges.forEach((e, i) => {
      const t = Math.max(0, Math.min(1, ((x - e.ax) * (e.bx - e.ax) + (y - e.ay) * (e.by - e.ay)) / e.length ** 2));
      const away = Math.hypot(x - e.ax - t * (e.bx - e.ax), y - e.ay - t * (e.by - e.ay));
      // Around a dot, several are as close. Lean toward the one whose middle is closest.
      const score = away + 0.12 * Math.hypot(x - e.x, y - e.y);
      if (away <= Math.max(0.42, REACH_PX * px) && score < least) {
        least = score;
        best = i;
      }
    });
    return best;
  }

  const from = (d: number, x: number, y: number) => Math.hypot(x - dots[d * 2], y - dots[d * 2 + 1]);
  const other = (e: number, d: number) => (edges[e].dots[0] === d ? edges[e].dots[1] : edges[e].dots[0]);

  function endDrag() {
    clearTimeout(hold);
    drag = null;
  }

  /** Follow the pointer to one place, along whichever edges it reaches the ends of. */
  function follow(drag: Drag, x: number, y: number) {
    if (!drag.trail.length) {
      // From a dot, or from partway along an edge once it's clear which way it's going.
      const start = ways.findIndex((_, d) => from(d, drag.x, drag.y) < 0.24);
      if (start >= 0) drag.trail = [start];
      else if (drag.edge >= 0) {
        const end = edges[drag.edge].dots.find((d) => from(d, x, y) < edges[drag.edge].length * 0.36);
        if (end !== undefined) {
          drag.trail = [other(drag.edge, end), end];
          drag.edges = [drag.edge];
        }
      }
    }
    for (;;) {
      const at = drag.trail.at(-1);
      if (at === undefined) return;
      const next = ways[at].find((e) => from(other(e, at), x, y) < edges[e].length * 0.42);
      if (next === undefined) return;
      const to = other(next, at);
      if (next === drag.edges.at(-1)) {
        drag.trail.pop();
        drag.edges.pop();
      } else {
        if (drag.edges.includes(next)) return;
        drag.trail.push(to);
        drag.edges.push(next);
      }
    }
  }

  boardEl.addEventListener("pointerdown", (e) => {
    if (drag || (e.button !== 0 && e.button !== 2) || !e.isPrimary || game.solved) return;
    const { x, y } = locate(e.clientX, e.clientY);
    boardEl.setPointerCapture(e.pointerId);
    keys = false;
    near = -1;
    const edge = edgeAt(e.clientX, e.clientY);
    drag = { id: e.pointerId, edge, right: e.button === 2, startX: e.clientX, startY: e.clientY, x, y, moved: false, held: false, trail: [], edges: [], what: LINE };
    if (e.button === 0 && edge >= 0) {
      hold = window.setTimeout(() => {
        if (!drag) return;
        drag.held = true;
        cycle(edge, -1);
        navigator.vibrate?.(8);
      }, LONG_PRESS_MS);
    }
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (!drag) {
      const over = e.pointerType === "mouse" && !game.solved ? edgeAt(e.clientX, e.clientY) : -1;
      if (keys || over !== near) {
        keys = false;
        near = over;
        paint();
      }
      return;
    }
    if (e.pointerId !== drag.id || drag.held) return;
    if (!drag.moved) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < SLIP_PX) return;
      drag.moved = true;
      clearTimeout(hold);
      if (hint || wrong.size) quiet();
    }
    const { x, y } = locate(e.clientX, e.clientY);
    const was = drag.trail.at(-1) === undefined ? { x: drag.x, y: drag.y } : last;
    // A quick drag skips dots, so look along the way too.
    const steps = Math.max(1, Math.ceil(Math.hypot(x - was.x, y - was.y) / 0.2));
    for (let k = 1; k <= steps; k++) follow(drag, was.x + ((x - was.x) * k) / steps, was.y + ((y - was.y) * k) / steps);
    last = { x, y };
    const what = drag.right ? NONE : LINE;
    drag.what = drag.edges.length && game.board()[drag.edges[0]] === what ? OPEN : what;
    paint();
  });
  let last = { x: 0, y: 0 };

  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { edge, right, moved, held, edges: along, what } = drag;
    endDrag();
    if (held) return;
    if (along.length) {
      lastTap = null;
      // Clearing only takes away what it's for: lines, or ruling out.
      const board = game.board();
      const all = what === OPEN ? along.filter((i) => board[i] === (right ? NONE : LINE)) : along;
      if (game.fill(Uint32Array.from(all), what)) return changed(all.at(-1)!, soundOf(what));
      return paint();
    }
    // A tap that slipped is still a tap, if it ends on the edge it started on.
    if (edge >= 0 && (!moved || edgeAt(e.clientX, e.clientY) === edge)) return cycle(edge, right ? -1 : 1);
    paint();
  });
  boardEl.addEventListener("pointercancel", () => {
    endDrag();
    paint();
  });
  boardEl.addEventListener("pointerleave", () => {
    if (near < 0) return;
    near = -1;
    paint();
  });
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".lp-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLDialogElement) return target.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-kind], [data-size], [data-level]");
    if (!t) return;
    for (const part of ["kind", "size", "level"] as const) {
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
        newGame(pick.kind, pick.size, pick.level);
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

  /** The closest edge that way, and not too far to the side. */
  function beyond(e: number, [dx, dy]: [number, number]): number {
    const { x, y } = edges[e];
    let best = e;
    let least = Infinity;
    edges.forEach((o, i) => {
      const along = (o.x - x) * dx + (o.y - y) * dy;
      const aside = Math.abs((o.x - x) * dy - (o.y - y) * dx);
      const score = along + 2.2 * aside;
      if (along > 0.1 && score < least) {
        least = score;
        best = i;
      }
    });
    return best;
  }

  /** For screen readers: the numbers on either side, and what it is. */
  function describe(e: number): string {
    const side = (f: number) => (f === clues.length ? "the outside" : clues[f] === BLANK ? "a blank" : String(clues[f]));
    const [f, g] = edges[e].faces;
    return `Between ${side(f)} and ${side(g)}, ${STATES[game.board()[e]]}`;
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

    const move = ARROWS[k];
    if (move) {
      // The first press only shows where the cursor is.
      if (keys) cursor = beyond(cursor, move);
      keys = true;
      near = -1;
      announce(describe(cursor));
      paint();
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    const set = (what: number) => {
      keys = true;
      put(cursor, what);
    };
    switch (k) {
      case " ":
      case "Enter":
        keys = true;
        cycle(cursor, e.shiftKey ? -1 : 1);
        break;
      case "l": set(LINE); break;
      case "x": set(NONE); break;
      case "Backspace":
      case "Delete": set(OPEN); break;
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
  open(saved && !saved.solved ? saved : create(saved?.kind ?? 0, saved?.size ?? 0, saved?.level ?? 0));

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}

/** One edge: what shows it's near, being hinted at, or under the cursor, then its line. */
function edgeHtml(state: string, ax: number, ay: number, bx: number, by: number): string {
  const line = `M${f2(ax)} ${f2(ay)}L${f2(bx)} ${f2(by)}`;
  return `<g class="lp-edge ${state}"><path class="lp-glow" d="${line}"/><path class="lp-line" d="${line}"/></g>`;
}
