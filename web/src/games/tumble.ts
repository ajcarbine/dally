import "./tumble.css";
import { appearanceButton } from "../appearance";
import { bubble, colorName } from "../bubble-sets";
import { critter, critterColor, Crowd, hasCritters } from "../bubble-sets/critters";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { blast, sideways, slices } from "../marks";
import { play } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Tumble } from "../wasm";

// No timer, and no record of past boards: only the one in play is saved, with its points.

const LEVELS = ["Easy", "Medium", "Hard"]; // codes from the Rust core

const SAVE_KEY = "dally.tumble";
const OPTIONS_KEY = "dally.tumble.options";

/** A press that strays less than this share of a square is a tap. Any further, it swaps. */
const DRAG = 0.35;

/** In milliseconds. A chain reaction has to be slow enough to follow. */
const SWAP = 170;
const GONE = 330;
/** How long the tiles a prism turns into power-ups show their marks before they go off. */
const TURN = 380;
/** Falling one square, which is quicker for each one after that. */
const FALL = 150;
/** How long everything holds still before a chain reaction goes on. */
const REST = 170;

/** What a prism has for a color. The rest are from 1 to 6. */
const PRISM = 7;
/** Power-ups, by their numbers in the Rust core. */
const POWERS: { name: string; from: string; mark: string }[] = [
  { name: "", from: "", mark: "" },
  { name: "Clears its row", from: "4 up", mark: sideways },
  { name: "Clears its column", from: "4 across", mark: `<g transform="rotate(90)">${sideways}</g>` },
  { name: "Clears all around it", from: "L or T", mark: blast },
  { name: "Clears the color it's swapped with", from: "5 in a line", mark: slices },
];
const [BURST, PRISMS] = [3, 4];

const colorOf = (kind: number) => kind & 7;
const powerOf = (kind: number) => kind >> 3;

/** A power-up's mark, on a coin `size` across. */
const coin = (power: number, size: number, x = 0, y = 0) =>
  `<g class="tb-coin" transform="translate(${x} ${y}) scale(${size / 100})"><circle class="disc" r="48"/>${size > 0.7 ? '<circle class="rim" r="41"/>' : ""}${POWERS[power].mark}</g>`;

const legend = `<ul class="tb-legend" role="list">${POWERS.slice(1)
  .map(({ name, from }, i) => `<li><svg viewBox="-.5 -.5 1 1" aria-hidden="true">${coin(i + 1, 1)}</svg><span><b>${from}</b>${name}</span></li>`)
  .join("")}</ul>`;

const OPTIONS = {
  endless: { label: "Endless", on: false },
  critters: { label: "Critters", on: false },
  left: { label: "Buttons on the left (wide screens)", on: false },
};
/** Whether the tiles are critters, for the home screen's picture to match. */
export const tumbleCritters = () => hasCritters && loadOptions(OPTIONS_KEY, OPTIONS).critters;

const KEYS = [
  ["Arrows", "Next tile, or swap the one picked up"],
  ["Space", "Pick up / put down"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New board"],
];

/** One step of a swap. The pairs are a square, and a power-up, a color, or how many layers it has left. */
interface Step {
  gone: number[];
  /** Those a prism turns into power-ups first. */
  turned: [number, number][];
  fired: [number, number][];
  made: [number, number][];
  added: [number, number][];
  uncovered: [number, number][];
  points: number;
}

function readChain(flat: number[]): Step[] {
  const steps: Step[] = [];
  let at = 0;
  const list = <T,>(read: () => T) => Array.from({ length: flat[at++] }, read);
  const pair = (): [number, number] => [flat[at++], flat[at++]];
  while (at < flat.length) {
    steps.push({ gone: list(() => flat[at++]), turned: list(pair), fired: list(pair), made: list(pair), added: list(pair), uncovered: list(pair), points: flat[at++] });
  }
  return steps;
}

export function mountTumble(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game tumble">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Tumble</h1>
        <div class="segmented" role="group" aria-label="New board by level">
          ${LEVELS.map((name, i) => `<button data-level="${i}" title="New ${name.toLowerCase()} board">${name}</button>`).join("")}
        </div>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="tb-play">
        <div class="tb-stage">
          <div class="tb-all">
            <div class="tb-top"><p class="tb-points"></p></div>
            <div class="tb-bar"><i></i></div>
            <div class="tb-frame"><div class="tb-covers"></div><div class="tb-board" role="application" tabindex="0" aria-label="Tumble board"></div><div class="tb-lights"></div></div>
          </div>
        </div>
        <div class="tb-panel">
          ${messageHtml}
          <div class="tb-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, `<button class="btn" data-act="restart">Start over</button>${legend}`, KEYS)}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".tumble");
  const boardEl = $(".tb-board");
  const pointsEl = $(".tb-points");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  const [undoBtn, redoBtn, hintBtn, newBtn] = ["undo", "redo", "hint", "new"].map((act) => $<HTMLButtonElement>(`[data-act="${act}"]`));
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  if (!hasCritters) $("[data-option=critters]").closest("label")!.remove();
  const withCritters = () => options.critters && hasCritters;
  const crowd = new Crowd(boardEl);
  let game!: Tumble;
  /** Squares are numbered up each column in turn, from the bottom left. */
  let [W, H] = [0, 0];
  /** The color of each tile, plus 8 times its power-up. */
  let kinds: Uint8Array = new Uint8Array();
  /** What's drawn on each square. */
  let tiles: (HTMLElement | null)[] = [];
  /** How many layers are drawn over each square. */
  let covers: Uint8Array = new Uint8Array();
  let picked = -1;
  let hint: number[] = [];
  let cursor = 0; // the square the arrow keys are on
  let keys = false; // show the cursor only while the keyboard is in use

  /* ---------- Board ---------- */
  const column = (square: number) => Math.floor(square / H);
  const row = (square: number) => square % H;

  /** The square that way, or -1 past the edge. */
  function beside(square: number, [dx, dy]: [number, number]) {
    const [x, y] = [column(square) + dx, row(square) + dy];
    return x >= 0 && x < W && y >= 0 && y < H ? x * H + y : -1;
  }

  /** The middle of a square, the way the critters see it: in squares from the top left. */
  const middle = (square: number, above = 0) => ({ x: column(square) + 0.5, y: H - row(square) - above - 0.5 });

  function kindName(kind: number) {
    if (!kind) return "Empty";
    if (colorOf(kind) === PRISM) return "Prism";
    const color = (withCritters() ? critterColor : colorName)(colorOf(kind));
    return powerOf(kind) ? `${color}, ${POWERS[powerOf(kind)].name.toLowerCase()}` : color;
  }

  /** Draw a tile: a bubble or a critter, with a mark if it's a power-up. A prism has no color, so it's all mark. */
  function draw(el: HTMLElement, kind: number, at: { x: number; y: number }) {
    const [color, power] = [colorOf(kind), powerOf(kind)];
    el.dataset.kind = String(kind);
    let inside = "";
    if (color === PRISM) inside = coin(power, 0.88);
    // A critter wears it to one side, so that its eyes show.
    else if (withCritters()) inside = critter(color, 0, 0, 0.92, el.dataset.who!, at) + (power ? coin(power, 0.44, 0.24, 0.25) : "");
    else inside = bubble(color, 0, 0, 0.88) + (power ? coin(power, 0.52) : "");
    el.innerHTML = `<svg viewBox="-.5 -.5 1 1" aria-hidden="true">${inside}</svg>`;
  }

  /** Put a tile on a square, or that many rows above it. */
  function put(el: HTMLElement, square: number, time = 0, pace = "", above = 0) {
    el.style.setProperty("--time", `${still.matches ? 0 : time}ms`);
    el.style.setProperty("--pace", pace || "ease-in-out");
    el.style.setProperty("--x", String(column(square)));
    el.style.setProperty("--y", String(row(square) + above));
    const face = el.querySelector<SVGGElement>(".critter");
    if (!face) return;
    const at = middle(square, above);
    Object.assign(face.dataset, at); // for one the crowd hasn't met yet
    crowd.move(el.dataset.who!, el.dataset.who!, at);
  }

  let born = 0;
  function tile(kind: number, square: number, above = 0) {
    const el = document.createElement("div");
    el.className = "tb-tile";
    el.dataset.who = String(born++); // so that a critter stays itself, wherever it goes
    draw(el, kind, middle(square, above));
    put(el, square, 0, "", above);
    return el;
  }

  /** Points for an endless game, or else how much is still covered. */
  function score(points: number) {
    const left = covers.filter((n) => n).length;
    const [count, unit] = game.endless ? [points, "points"] : [left, "covered"];
    pointsEl.innerHTML = `${count.toLocaleString()} <small>${unit}</small>`;
    const bar = $(".tb-bar");
    bar.hidden = game.endless;
    if (game.endless) return;
    bar.style.setProperty("--done", String(1 - covers.reduce((sum, n) => sum + n, 0) / game.coveredAtFirst));
    bar.classList.toggle("full", !left);
  }

  /** Draw what covers each square. It goes under the tiles, and doesn't move with them. */
  function cover() {
    covers = game.covers();
    const els = Array.from(covers, (n, square) => {
      const el = document.createElement("i");
      el.dataset.layers = String(n);
      el.style.cssText = `--x:${column(square)};--y:${row(square)}`;
      return el;
    });
    $(".tb-covers").replaceChildren(...els);
  }

  /** A square loses a layer, which lifts off it. */
  function uncover(square: number, left: number) {
    covers[square] = left;
    ($(".tb-covers").children[square] as HTMLElement).dataset.layers = String(left);
    flash("tb-lift", column(square) + 0.5, row(square) + 0.5);
  }

  /** Draw the board as it is in the game, with nothing moving. Tiles already in place stay, unless `anew`. */
  function build(anew = false) {
    kinds = game.board();
    crowd.calm(); // in case it was cut short
    const before = tiles;
    tiles = Array.from(kinds, (kind, square) => {
      if (!kind) return null;
      const el = before[square];
      if (anew || el?.dataset.kind !== String(kind)) return tile(kind, square);
      el.className = "tb-tile";
      put(el, square);
      return el;
    });
    cover();
    score(game.points);
    boardEl.replaceChildren(...tiles.filter((el) => el !== null));
  }

  function paint() {
    tiles.forEach((el, i) => {
      if (!el) return;
      let cls = "tb-tile";
      if (el.classList.contains("made")) cls += " made";
      if (i === picked) cls += " picked";
      if (hint.includes(i)) cls += " hint";
      if (keys && i === cursor) cls += " cursor";
      if (el.className !== cls) el.className = cls;
    });
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = game.won || game.lost;
    newBtn.classList.toggle("primary", (game.won || game.lost) && !finish);
    screen.classList.toggle("left", options.left);
    const watched = drag?.square ?? (picked >= 0 ? picked : (hint[0] ?? -1));
    crowd.watch(watched < 0 ? null : middle(watched));
    root.querySelectorAll<HTMLElement>("[data-level]").forEach((b) => b.setAttribute("aria-pressed", String(Number(b.dataset.level) === game.level)));
  }

  /* ---------- Motion ---------- */
  /** Skips to the end of whatever is still moving. */
  let finish: (() => void) | null = null;
  let timer = 0;

  /** Do these in turn, each after a wait. `finish` skips to the last one. */
  function inTurn(steps: { wait: number; run: () => void }[], last: () => void) {
    finish = () => {
      clearTimeout(timer);
      finish = null;
      last();
    };
    const next = () => {
      const step = steps.shift();
      if (!step) return finish?.();
      timer = window.setTimeout(() => {
        step.run();
        next();
      }, step.wait);
    };
    next();
  }

  /** Whatever is above a gap falls into it, new ones too. Returns how long that takes. */
  function fall(added: Step["added"]) {
    let farthest = 0;
    const drop = (el: HTMLElement, square: number, rows: number) => {
      put(el, square, FALL * Math.sqrt(rows), "cubic-bezier(.45, 0, .85, .75)");
      farthest = Math.max(farthest, rows);
    };
    // The new ones start just above the board, as far up as they have to fall.
    const fresh = added.map(([square, color]) => {
      const beside = added.map(([other]) => other).filter((other) => column(other) === column(square));
      const rows = H - 1 - row(Math.max(...beside)) + beside.length;
      const el = tile(color, square, rows);
      boardEl.append(el);
      return { el, square, rows };
    });
    void boardEl.offsetWidth; // so that they move from there
    for (let x = 0; x < W; x++) {
      let to = x * H;
      for (let from = to; from < (x + 1) * H; from++) {
        const el = tiles[from];
        if (!el) continue;
        if (from !== to) {
          drop(el, to, from - to);
          [tiles[to], tiles[from]] = [el, null];
        }
        to++;
      }
    }
    for (const { el, square, rows } of fresh) {
      drop(el, square, rows);
      tiles[square] = el;
    }
    return FALL * Math.sqrt(farthest);
  }

  function trade(a: number, b: number, time = SWAP) {
    [tiles[a], tiles[b]] = [tiles[b], tiles[a]];
    for (const i of [a, b]) if (tiles[i]) put(tiles[i], i, time);
  }

  /** Something drawn over the board for a moment, whatever the tiles do meanwhile. `x` and `y` are its middle, in squares from the bottom left. */
  function flash(cls: string, x: number, y: number, text = "") {
    const el = document.createElement("div");
    el.className = cls;
    el.textContent = text;
    el.style.cssText = `--x:${x};--y:${y}`;
    el.addEventListener("animationend", () => el.remove());
    $(".tb-lights").append(el);
  }

  /** What a power-up does, as light. Two bursts swapped with each other are `big`. */
  function fire(square: number, power: number, big = false) {
    flash(`tb-blast ${["", "across", "up", "burst", "prism"][power]}${big ? " big" : ""}`, column(square) + 0.5, row(square) + 0.5);
  }

  /** A tile turns into a power-up. */
  function become(square: number, power: number) {
    const el = tiles[square];
    if (!el) return;
    draw(el, 8 * power + (power === PRISMS ? PRISM : colorOf(Number(el.dataset.kind))), middle(square));
    el.classList.add("made");
  }

  /** The middle of everything a step clears, in squares from the bottom left. */
  function center({ gone, made }: Step) {
    const at = [...gone, ...made.map(([square]) => square)];
    const mean = (of: (square: number) => number) => at.reduce((sum, square) => sum + of(square) + 0.5, 0) / at.length;
    return { x: mean(column), y: mean(row) };
  }

  /** The points a step makes, rising from the middle of it. */
  function gain(step: Step) {
    const { x, y } = center(step);
    flash("tb-gain", Math.max(0.8, Math.min(W - 0.8, x)), Math.min(H - 1, y), `+${step.points.toLocaleString()}`);
  }

  /** The critters a step clears see it coming, `wait` milliseconds from now. */
  function alarm(step: Step | undefined, wait = 0) {
    crowd.alarm((step?.gone ?? []).map((i) => Number(tiles[i]?.dataset.who ?? -1)), wait / 1000);
  }

  /** A win sends a hop through what's left, from the bottom left. */
  function cheer() {
    if (still.matches) return;
    tiles.forEach((el, i) =>
      el?.firstElementChild!.animate([0, -22, 0].map((y) => ({ transform: `translateY(${y}%)` })), { duration: 380, delay: 45 * (column(i) + row(i)), easing: "ease-in-out" }),
    );
  }

  /** Lines nothing up, so they go back. */
  function bounce(a: number, b: number) {
    announce("Lines nothing up");
    if (still.matches) return;
    trade(a, b);
    inTurn([{ wait: SWAP + 40, run: () => trade(a, b) }, { wait: SWAP, run: () => {} }], () => {
      build(); // in case it was cut short, with the two still traded
      paint();
    });
  }

  function deny(square: number) {
    if (still.matches) return;
    tiles[square]?.firstElementChild!.animate([0, -6, 6, 0].map((x) => ({ transform: `translateX(${x}%)` })), { duration: 180 });
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function load(): Tumble | undefined {
    try {
      return Tumble.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }

  /** Show the game as it now is. */
  function refresh() {
    picked = -1;
    hint = [];
    build();
    comment();
    paint();
    persist();
  }

  function open(next: Tumble) {
    finish?.();
    drag = null;
    game?.free();
    game = next;
    tiles = [];
    crowd.clear();
    [W, H] = [game.columns, game.rows];
    // The switch says what's being played, even after going back to the last board.
    setOption("endless", game.endless);
    $(".tb-frame").style.cssText = `--columns:${W};--rows:${H};--gone:${GONE}ms`;
    cursor = Math.floor(W / 2) * H;
    refresh();
  }

  function newGame(level = game.level) {
    finish?.();
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.won ? game.save() : null;
    open(new Tumble(level, options.endless, ...randomSeed()));
    if (!previous) return;
    announce("New board");
    say("", {
      label: "Restore last board",
      run: () => {
        const old = Tumble.load(previous);
        if (old) open(old);
      },
    });
  }

  /* ---------- Moves ---------- */
  /** What there is to say about the board as it stands. */
  function comment() {
    if (game.won) say("All uncovered");
    else if (game.lost) say("No moves left", { label: "Undo", run: undo });
    else say("");
  }

  function swap(a: number, b: number) {
    finish?.();
    picked = -1;
    if (hint.length) quiet();
    if (b < 0 || !kinds[a] || !kinds[b]) {
      paint();
      return deny(a);
    }
    const chain = readChain([...game.chain(a, b)]);
    if (!chain.length) {
      paint();
      return bounce(a, b);
    }
    let { points } = game;
    const bursts = [a, b].every((i) => powerOf(kinds[i]) === BURST);
    const names = [a, b].map((i) => kindName(kinds[i])).join(" and ");
    game.swap(a, b);
    persist();
    const cleared = chain.reduce((sum, { gone, made }) => sum + gone.length + made.length, 0);
    const uncovered = game.covers().filter((n) => n).length;
    const result = game.endless ? `${game.points - points} points` : uncovered ? `${uncovered} still covered` : "all uncovered";
    const made = chain.flatMap((step) => step.made).map(([, power]) => `, made a tile that ${POWERS[power].name.toLowerCase()}`);
    announce(`Swapped ${names}. Cleared ${cleared}${chain.length > 1 ? ` in ${chain.length} steps` : ""}${made.join("")}, ${result}`);
    kinds = game.board();
    const sound = ({ gone, fired }: Step) => play(fired.length > 1 || fired.some(([, power]) => power >= BURST) ? "burst" : gone.length < 5 ? "pop" : "pops");
    const last = () => {
      build();
      comment();
      paint();
      if (game.lost) play("lost");
      if (!game.won) return;
      play("win");
      cheer();
    };
    if (still.matches) {
      sound(chain.reduce((most, step) => (step.points > most.points ? step : most)));
      return last();
    }
    trade(a, b);
    alarm(chain[0]);
    const steps = chain.flatMap((step, n) => {
      const { gone, turned, fired, made, added, uncovered } = step;
      const turn = {
        wait: 0,
        run: () => turned.forEach(([i, power]) => become(i, power)),
      };
      const taken = {
        wait: turned.length ? TURN : 0,
        run: () => {
          sound(step);
          uncovered.forEach(([i, left]) => uncover(i, left));
          score((points += step.points));
          for (const i of gone) {
            tiles[i]?.classList.remove("made");
            tiles[i]?.classList.add("gone");
          }
          made.forEach(([i, power]) => become(i, power));
          fired.forEach(([i, power]) => fire(i, power, bursts && !n && (i === a || i === b)));
          if (game.endless) gain(step);
        },
      };
      const fell = {
        wait: GONE,
        run: () => {
          for (const i of gone) {
            tiles[i]?.remove();
            tiles[i] = null;
          }
          landed.wait = fall(added);
        },
      };
      // How long it falls for isn't known until it does.
      const landed = {
        wait: 0,
        run: () => {
          const { x, y } = center(step);
          crowd.bump(x, H - y);
          crowd.calm();
          alarm(chain[n + 1]);
        },
      };
      return [...(turned.length ? [turn] : []), taken, fell, landed, { wait: REST, run: () => {} }];
    });
    steps[0].wait = SWAP;
    inTurn(steps, last);
    paint();
  }

  function step(move: () => boolean) {
    finish?.();
    if (drag || !move()) return false;
    play("undo");
    refresh();
    return true;
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  function pick(square: number) {
    picked = square;
    if (hint.length) quiet();
    paint();
  }

  const near = (a: number, b: number) => Math.abs(column(a) - column(b)) + Math.abs(row(a) - row(b)) === 1;

  function tap(square: number) {
    if (!kinds[square]) return pick(-1);
    if (picked >= 0 && near(picked, square)) return swap(picked, square);
    play("tile");
    pick(picked === square ? -1 : square);
  }

  /* ---------- Help ---------- */
  function quiet() {
    hint = [];
    comment();
  }

  const dismiss = {
    label: "Dismiss hint",
    dismiss: true,
    run: () => {
      quiet();
      paint();
    },
  };

  function nextHint() {
    finish?.();
    if (game.won || game.lost || drag) return;
    if (hint.length) return swap(hint[0], hint[1]);
    hint = [...game.hint()!];
    picked = -1;
    say("", { label: "Swap", run: nextHint }, dismiss);
    announce(`Swap ${name(hint[0])} with ${name(hint[1])}`);
    paint();
  }

  const name = (square: number) => `${kindName(kinds[square])}, ${["", "covered, ", "covered twice, "][covers[square]]}column ${column(square) + 1}, row ${H - row(square)}`;

  /* ---------- Pointer ---------- */
  let drag: { id: number; square: number; x: number; y: number } | null = null;

  boardEl.addEventListener("pointerdown", (e) => {
    if (drag || e.button !== 0 || !e.isPrimary) return;
    finish?.();
    keys = false;
    const r = boardEl.getBoundingClientRect();
    const [x, y] = [Math.floor(((e.clientX - r.left) / r.width) * W), Math.floor(((r.bottom - e.clientY) / r.height) * H)];
    const square = beside(0, [x, y]);
    if (square < 0 || !kinds[square]) return pick(-1);
    boardEl.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, square, x: e.clientX, y: e.clientY };
    paint();
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (drag?.id !== e.pointerId) return;
    const [dx, dy] = [e.clientX - drag.x, drag.y - e.clientY];
    if (Math.max(Math.abs(dx), Math.abs(dy)) < (DRAG * boardEl.clientWidth) / W) return;
    const { square } = drag;
    drag = null; // one swap to a drag
    swap(square, beside(square, Math.abs(dx) > Math.abs(dy) ? [Math.sign(dx), 0] : [0, Math.sign(dy)]));
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { square } = drag;
    drag = null;
    tap(square);
  });
  boardEl.addEventListener("pointercancel", (e) => {
    if (drag?.id === e.pointerId) drag = null;
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".tb-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target === dialog) return dialog.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-level]");
    if (!t) return;
    if (t.dataset.level) return newGame(Number(t.dataset.level));
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": dialog.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": nextHint(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        step(() => game.restart());
        break;
    }
  });

  /** Draw every tile again, since what they look like has changed. */
  function redraw() {
    finish?.();
    build(true);
    paint();
  }
  const setOption = bindOptions(dialog, OPTIONS_KEY, options, (name) => {
    if (name !== "endless") return redraw();
    dialog.close();
    newGame();
  });

  // Anything the player does keeps the critters up.
  for (const event of ["pointermove", "pointerdown"]) screen.addEventListener(event, () => crowd.stir());
  // Each theme's critters have their own eyes.
  const themes = new MutationObserver(redraw);
  themes.observe(document.documentElement, { attributeFilter: ["data-theme"] });

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, 1],
    ArrowDown: [0, -1],
  };

  function arrow(way: [number, number]) {
    const to = beside(cursor, way);
    if (picked >= 0) {
      swap(picked, to);
    } else {
      // The first press only shows where the cursor is.
      if (keys && to >= 0) cursor = to;
      announce(name(cursor));
    }
    keys = true;
    paint();
  }

  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey || drag) return;
    crowd.stir();
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button")) return;
    if (ARROWS[k]) {
      finish?.();
      arrow(ARROWS[k]);
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case " ":
      case "Enter":
        finish?.();
        if (keys && kinds[cursor]) {
          announce(picked === cursor ? "Put down" : "Picked up");
          pick(picked === cursor ? -1 : cursor);
        }
        keys = true;
        paint();
        break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        pick(-1);
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  const saved = load();
  open(saved && !saved.won ? saved : new Tumble(saved?.level ?? 0, options.endless, ...randomSeed()));

  return () => {
    clearTimeout(timer);
    crowd.stop();
    themes.disconnect();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
