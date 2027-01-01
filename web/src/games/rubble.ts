import "./rubble.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { play } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Rubble } from "../wasm";

// No timer, and no record of past games: only the one in play is saved, with its points.

const LEVELS = ["Easy", "Medium", "Hard"];
const SAVE_KEY = "dally.rubble.v1";

/** By number, as in the Rust core. The marks are drawn from the middle, about 60 across. */
const POWERS: Record<number, { name: string; mark: string }> = {
  1: { name: "Wider paddle", mark: `<rect x="-13" y="-7" width="26" height="14" rx="2"/><path d="M-15-17v34L-33 0zM15-17v34L33 0z"/>` },
  2: { name: "Extra ball", mark: `<path fill-rule="evenodd" d="M0-26a26 26 0 100 52 26 26 0 000-52zM-4.5-15h9V-4.5H15v9H4.5V15h-9V4.5H-15v-9h10.5z"/>` },
  3: { name: "Three balls", mark: `<circle cy="-13" r="11.5"/><circle cx="-14.5" cy="11.5" r="11.5"/><circle cx="14.5" cy="11.5" r="11.5"/>` },
  4: { name: "Bricks raised", mark: `<rect x="-25" y="-26" width="50" height="9" rx="2"/><path d="M0-14L20 7H8v18H-8V7h-12z"/>` },
};

/** The pitch for where a ball comes down on the paddle: low at the left end (0), and high at the right (200). */
const bounce = (spot: number) => 1.5 ** ((spot - 100) / 100);

/** Corners of a hexagon, from the right and clockwise. */
const corners = (r: number) => [0, 1, 2, 3, 4, 5].map((i) => [r * Math.cos((i * Math.PI) / 3), r * Math.sin((i * Math.PI) / 3)]);
const points = (at: number[][]) => at.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
const [rim, table] = [corners(46), corners(35)];
const facets = rim.map((_, i) => `<polygon class="f${i}" points="${points([rim[i], rim[(i + 1) % 6], table[(i + 1) % 6], table[i]])}"/>`).join("");
/** A power-up is a cut gem. */
const gem = (power: number) =>
  `<svg class="rb-gem g${power}" viewBox="-50 -44 100 88" aria-hidden="true"><polygon class="rim" points="${points(rim)}"/>${facets}<g>${POWERS[power].mark}</g></svg>`;

const BURST = 1;
const SOLID = 2;
const MOVER = 3;
const KINDS: Record<number, { name: string; css: string; icon: string }> = {
  0: { name: "", css: "", icon: "" },
  [BURST]: {
    name: "Bursts",
    css: " burst",
    icon: `<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 0l2.700 7.200 7-3.200-3.200 7L24 12l-5.500 2.900 3.200 6.800-7-3.200L12 24l-2.700-5.500-7 3.200 3.200-6.800L0 12l5.500-1L2.300 4l7 3.200z"/></svg>`,
  },
  [SOLID]: { name: "Can't be broken", css: " solid", icon: "" },
  [MOVER]: { name: "Slides", css: " mover", icon: "" },
};

/** What a brick looks like, from the core's byte for it and its color. One that holds a power-up
    looks like any other. */
function brickFace(byte: number, paint: number) {
  const hits = byte & 3;
  const kind = (byte >> 2) & 3;
  return {
    css: `rb-brick k${hits} p${paint}${KINDS[kind].css}`,
    html: `${KINDS[kind].icon}${hits > 1 ? hits : ""}`,
  };
}

/** Any of the bricks' colors will do. */
const LEGEND_PAINT = 6;
/** What everything is, for the Options sheet. */
const legend = () => {
  const powers = Object.entries(POWERS).map(([power, { name }]) => [gem(Number(power)), name]);
  const brick = (byte: number, name: string) => {
    const { css, html } = brickFace(byte, LEGEND_PAINT);
    return [`<span class="${css}">${html}</span>`, name];
  };
  const bricks = [BURST, SOLID, MOVER].map((kind) => brick(1 | (kind << 2), KINDS[kind].name));
  return `<ul class="rb-legend" role="list">${[...powers, ...bricks].map(([icon, name]) => `<li>${icon}${name}</li>`).join("")}</ul>`;
};
const OPTIONS_KEY = "dally.rubble.options";

// The board's geometry, as in the Rust core. Lengths are in bricks' widths.
const WIDTH = 10;
const MOST_BALLS = 9;
/** Seconds that each wider paddle lasts, as they add up. The last one runs out first. */
const WIDE_FOR = [15, 10, 5];
const ROW = 0.6;
/** Rows of bricks that start out above the top. */
const HIDDEN = 4;
const LINE = 9.6;
const PADDLE_Y = 11.7;
/** The top's height, above the bricks. */
const TOP = 0.5;
/** From the top's upper side to the bottom. */
const HEIGHT = 13.2;
/** The furthest from straight up that a ball can be launched, in degrees. */
const LIMIT = 70;

/** How far the arrow keys move the paddle in a second, and with Shift. */
const KEY_SPEED = 13;
const KEY_SPEED_FINE = 4;
/** The same for aiming, in degrees. */
const KEY_TURN = 80;
const KEY_TURN_FINE = 20;
/** How far a finger moves the paddle, for each bit it moves itself. One swipe has to be enough to
    cross the board. It's the same at any speed, so it can be relied on in a hurry. */
const REACH = 1.8;
/** Of the usual speed, with the option on. */
const SLOW = 0.65;
/** The most seconds a frame can count for, so a hitch slows the ball rather than losing it. */
const LONGEST_FRAME = 0.05;
/** Milliseconds for the ball to get back up to speed after a pause, so there's time to reach it. */
const EASE = 1000;
/** Milliseconds between frames that count as a freeze. The ball gets back up to speed after one too. */
const FREEZE = 200;
/** Milliseconds between saves while the ball is in motion. */
const SAVE_EVERY = 2000;

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const OPTIONS = {
  slow: { label: "Slower ball", on: reducedMotion() },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["← / →", "Aim, then move"],
  ["Shift+← / →", "Aim or move finely"],
  ["Space", "Launch, pause, or resume"],
  ["N", "New game"],
  ["Esc", "Pause"],
];

/** What phones have in Options instead of as buttons. */
const PHONE_ACTIONS = `
  <button class="btn phone" data-act="restart">Restart board</button>
  <button class="btn phone" data-act="new">New game</button>`;

/** A length in bricks' widths, as CSS. */
const u = (n: number) => `${n * 10}cqw`;

export function mountRubble(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key?: string) =>
    `<button class="btn" data-act="${act}"${key ? ` title="${label} (${key})"` : ""}>${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game rubble">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Rubble</h1>
        <div class="segmented" role="group" aria-label="New game by level">
          ${LEVELS.map((name, i) => `<button data-level="${i}" title="New ${name.toLowerCase()} game">${name}</button>`).join("")}
        </div>
        <button class="btn ghost phone" data-act="pause"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="rb-play">
        <div class="rb-stage">
          <div class="rb-status"><p class="rb-points"></p><p class="rb-number"></p></div>
          <div class="rb-board" role="application" tabindex="0" aria-label="Rubble board">
            <div class="rb-field">
              <div class="rb-line" style="top:${u(LINE)}"></div>
              <div class="rb-bricks"></div>
              <div class="rb-top"></div>
              <div class="rb-spares" role="img"></div>
              <div class="rb-effects">
                <span hidden>${gem(1)}<span class="rb-bars">${WIDE_FOR.map((secs) => `<b style="width:${secs * 0.6}cqw"><i></i></b>`).join("")}</span></span>
              </div>
              <div class="rb-bits"></div>
              <div class="rb-aim"></div>
              <div class="rb-paddle"><i></i></div>
              <div class="rb-balls">${`<div class="rb-ball" hidden><i></i></div>`.repeat(MOST_BALLS)}</div>
            </div>
            <div class="rb-veil"><span>${icons.play}</span></div>
            <div class="rb-over"><p></p><button class="btn" data-act="new">Play again</button></div>
          </div>
        </div>
        <div class="rb-panel">
          ${messageHtml}
          <div class="rb-tools">
            ${tool("pause", icons.pause, "Pause", "Space")}
            ${tool("restart", icons.restart, "Restart board")}
            ${tool("new", icons.refresh, "New game", "N")}
          </div>
          <div class="pad" aria-hidden="true"></div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, PHONE_ACTIONS + legend(), KEYS)}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".rubble");
  const stage = $(".rb-stage");
  const boardEl = $(".rb-board");
  const pad = $(".pad");
  const [top, wall, spares, bits, aimEl, paddleEl] = [
    ".rb-top", ".rb-bricks", ".rb-spares", ".rb-bits", ".rb-aim", ".rb-paddle",
  ].map((sel) => $(sel));
  const ballEls = [...root.querySelectorAll<HTMLElement>(".rb-ball")];
  const pointsEl = $(".rb-points");
  const wideEl = $(".rb-effects > span");
  const wideBars = [...wideEl.querySelectorAll<HTMLElement>("b")];
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  // Phones have their own, elsewhere on the screen.
  const [pauseBtns, restartBtns] = ["pause", "restart"].map((act) => root.querySelectorAll<HTMLButtonElement>(`[data-act="${act}"]`));

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Rubble;
  /** Only while the ball is in motion: at rest, there's nothing to pause. */
  let paused = false;
  /** Where the next ball will go, in degrees right of straight up. Null while the pointer is too low to say. */
  let aim: number | null = 0;
  let bricks: (HTMLElement | null)[] = [];
  let movers: (HTMLElement | null)[] = [];
  /** Falling power-ups, by the core's number for each. */
  const falling = new Map<number, HTMLElement>();

  const done = () => game.solved || game.over;
  const live = () => game.flying && !paused;

  /* ---------- Board ---------- */
  /** The upper side of a row of cells, before the bricks come down. */
  const rowY = (row: number) => (row - HIDDEN) * ROW;

  function brickEl(byte: number, paint: number) {
    if (!byte) return null;
    const el = document.createElement("div");
    el.dataset.paint = String(paint);
    face(el, byte);
    wall.append(el);
    return el;
  }
  function face(el: HTMLElement, byte: number) {
    const { css, html } = brickFace(byte, Number(el.dataset.paint));
    el.className = css;
    el.innerHTML = html;
  }
  function drawBricks() {
    wall.replaceChildren();
    const paints = game.paints();
    bricks = Array.from(game.bricks(), (byte, cell) => {
      const el = brickEl(byte, paints[cell]);
      if (el) el.style.transform = `translate(${u(cell % WIDTH)}, ${u(rowY(Math.floor(cell / WIDTH)))})`;
      return el;
    });
    const now = game.movers();
    movers = Array.from(game.moverPaints(), (paint, i) => brickEl(now[3 * i], paint));
  }

  /** A ball or a burst hit this one, and this is what's left of it. */
  function hit(set: (HTMLElement | null)[], i: number, left: number) {
    const el = set[i];
    if (!el) return;
    const burst = el.classList.contains("burst");
    play(burst && !left ? "burst" : el.classList.contains("solid") ? "clink" : left ? "tap" : "smash");
    if (left) {
      face(el, left);
      if (!reducedMotion()) el.animate([{ filter: "brightness(1.35)" }, { filter: "none" }], { duration: 160, easing: "ease-out" });
      return;
    }
    const now = game.movers();
    const x = set === bricks ? i % WIDTH : now[3 * i + 2];
    const y = game.depth + rowY(set === bricks ? Math.floor(i / WIDTH) : now[3 * i + 1]);
    const color = getComputedStyle(el).backgroundColor;
    if (!el.classList.contains("solid")) lightFrom(x + 0.5, y + ROW / 2 + TOP);
    el.remove();
    set[i] = null;
    if (reducedMotion()) return;
    crumble(x, y, color);
    if (burst) boom(x + 0.5, y + ROW / 2);
  }

  /** A win lights up the board from the last brick, all the way to the farthest corner. */
  function lightFrom(x: number, y: number) {
    const reach = Math.hypot(Math.max(x, WIDTH - x), Math.max(y, HEIGHT - y));
    for (const [name, share] of [["x", x / WIDTH], ["y", y / HEIGHT], ["reach", reach / WIDTH]] as const) {
      boardEl.style.setProperty(`--${name}`, `${(100 * share).toFixed(1)}%`);
    }
  }

  /** What's left of a brick falls away. */
  function crumble(x: number, y: number, color: string) {
    for (let i = 0; i < 6; i++) {
      const bit = document.createElement("div");
      bit.className = "rb-bit";
      bit.style.cssText = `left:${u(x + 0.05 + (i % 3) * 0.32)};top:${u(y + 0.05 + Math.floor(i / 3) * 0.27)};background:${color}`;
      bits.append(bit);
      const drift = ((i % 3) - 1) * 0.3 + (Math.random() - 0.5) * 0.4;
      const fall = 1.6 + Math.random() * 1.4;
      const turn = (Math.random() - 0.5) * 240;
      bit.animate(
        [
          { transform: "none", opacity: 1 },
          { opacity: 0.9, offset: 0.5 },
          { transform: `translate(${u(drift)}, ${u(fall)}) rotate(${turn}deg) scale(.5)`, opacity: 0 },
        ],
        { duration: 420 + Math.random() * 160, easing: "cubic-bezier(.4, 0, .9, .7)" },
      ).onfinish = () => bit.remove();
    }
  }
  /** How far a burst reaches. */
  function boom(x: number, y: number) {
    const ring = document.createElement("div");
    ring.className = "rb-boom";
    ring.style.cssText = `left:${u(x - 1.5)};top:${u(y - 0.9)}`;
    bits.append(ring);
    ring.animate([{ transform: "scale(.2)", opacity: 0.9 }, { transform: "none", opacity: 0 }], { duration: 320, easing: "ease-out" }).onfinish = () => ring.remove();
  }

  function drawTop() {
    const { patience, bounces } = game;
    top.innerHTML = Array.from({ length: patience }, (_, i) => `<i${i < bounces ? ` class="on"` : ""}></i>`).join("");
    top.classList.toggle("last", patience > 0 && bounces === patience - 1);
  }

  const move = (el: HTMLElement, x: number, y: number, more = "") => (el.style.transform = `translate(${u(x)}, ${u(y)})${more}`);

  /** As last put on the screen. */
  let shown = -1;
  const pointsHtml = () => `${game.points.toLocaleString()} <small>points</small>`;

  /** Only what changes as the ball moves, so it can run every frame. */
  function place() {
    if (game.points !== shown) {
      shown = game.points;
      pointsEl.innerHTML = pointsHtml();
    }
    move(wall, 0, game.depth);
    move(paddleEl, game.paddle - game.width / 2, PADDLE_Y);
    paddleEl.style.width = u(game.width);

    const balls = game.inPlay();
    ballEls.forEach((el, i) => {
      el.hidden = 2 * i >= balls.length;
      if (!el.hidden) move(el, balls[2 * i], balls[2 * i + 1]);
    });
    aimEl.hidden = game.flying || done() || aim === null;
    if (!aimEl.hidden) move(aimEl, balls[0], balls[1], ` rotate(${aim}deg)`);

    if (movers.length) {
      const now = game.movers();
      movers.forEach((el, i) => el && move(el, now[3 * i + 2], rowY(now[3 * i + 1])));
    }

    const drops = game.drops();
    const ids = new Set<number>();
    for (let i = 0; i < drops.length; i += 4) {
      const [id, power, x, y] = drops.subarray(i, i + 4);
      ids.add(id);
      let el = falling.get(id);
      if (!el) {
        el = document.createElement("div");
        el.className = "rb-drop";
        el.innerHTML = `<i>${gem(power)}</i>`;
        bits.append(el);
        falling.set(id, el);
      }
      move(el, x, y);
    }
    falling.forEach((el, id) => {
      if (ids.has(id)) return;
      el.remove();
      falling.delete(id);
    });

    wideEl.hidden = !game.wide;
    let left = game.wide;
    wideBars.forEach((bar, i) => {
      bar.hidden = left <= 0;
      if (!bar.hidden) (bar.firstElementChild as HTMLElement).style.transform = `scaleX(${Math.min(1, left / WIDE_FOR[i])})`;
      left -= WIDE_FOR[i];
    });
  }

  /** Everything but the bricks. */
  function paint() {
    const over = done();
    boardEl.classList.toggle("done", over);
    boardEl.classList.toggle("solved", game.solved);
    boardEl.classList.toggle("over", game.over);
    boardEl.classList.toggle("crushed", game.crushed);
    $(".rb-number").textContent = `Board ${game.cleared + 1}`;
    $(".rb-over p").innerHTML = pointsHtml();
    boardEl.classList.toggle("live", live());
    boardEl.classList.toggle("paused", paused);
    pad.classList.toggle("off", over);
    const spare = Math.max(0, game.balls - 1);
    spares.innerHTML = "<i></i>".repeat(spare);
    spares.setAttribute("aria-label", `${spare} spare`);
    drawTop();
    place();

    const [icon, label] = paused ? [icons.play, "Resume"] : [icons.pause, "Pause"];
    pauseBtns.forEach((b) => {
      b.disabled = !game.flying;
      if (b.title.startsWith(label)) return;
      b.innerHTML = b.classList.contains("phone") ? icon : `${icon}<span>${label}</span>`;
      b.title = `${label} (Space)`;
      b.setAttribute("aria-label", label);
    });
    restartBtns.forEach((b) => (b.disabled = !game.started));
    root.querySelectorAll<HTMLButtonElement>("[data-level]").forEach((b) =>
      b.setAttribute("aria-pressed", String(Number(b.dataset.level) === game.level)),
    );
    screen.classList.toggle("left", options.left);
  }

  /** What to say about the board as it now is. */
  function report() {
    if (game.solved) say("Cleared!", { label: "Next board", run: nextBoard });
    else if (game.over) say(game.crushed ? "Over the line" : "Out of balls");
    else say("");
  }

  /* ---------- Saving ---------- */
  let savedAt = 0;
  function persist() {
    savedAt = performance.now();
    store(SAVE_KEY, toB64(game.save()));
  }

  /** Show the board as it now is. A ball in motion waits to be resumed. */
  function show() {
    paused = game.flying;
    aim = 0;
    press = null;
    bits.replaceChildren();
    falling.clear();
    report();
    drawBricks();
    paint();
    persist();
  }
  function open(next: Rubble) {
    game?.free();
    game = next;
    show();
  }

  /** There's no undo, so make it easy to go back after leaving a game by accident. */
  function leave(change: () => void, news: string) {
    const previous = (game.started || game.cleared) && !game.over ? game.save() : null;
    change();
    announce(news);
    if (!previous) return;
    say("", {
      label: "Restore last game",
      run: () => {
        const old = Rubble.load(previous);
        if (old) open(old);
      },
    });
  }
  const newGame = (level = game.level) => leave(() => open(game.another(level, ...randomSeed())), "New game");
  function nextBoard() {
    open(game.next(...randomSeed()));
    announce(`Board ${game.cleared + 1}. ${game.balls} ${game.balls === 1 ? "ball" : "balls"}`);
  }
  const restart = () =>
    leave(() => {
      game.restart();
      show();
    }, "Board restarted");

  /* ---------- Time ---------- */
  let frameId = 0;
  let last = 0;
  let resumedAt = -Infinity;
  /** Which arrow keys are down. */
  const held = new Set<string>();
  let fine = false;

  /** Keep frames coming while something is in motion. */
  function wake() {
    if (!frameId && (live() || held.size)) frameId = requestAnimationFrame(frame);
    else if (!frameId) last = 0;
  }

  function frame(now: number) {
    frameId = 0;
    const seconds = last ? Math.min((now - last) / 1000, LONGEST_FRAME) : 0;
    const froze = last > 0 && now - last > FREEZE;
    last = now;
    const way = Number(held.has("ArrowRight")) - Number(held.has("ArrowLeft"));
    if (way && live()) game.steer(game.paddle + way * (fine ? KEY_SPEED_FINE : KEY_SPEED) * seconds);
    else if (way && !game.flying) turn((aim ?? 0) + way * (fine ? KEY_TURN_FINE : KEY_TURN) * seconds);
    if (live()) {
      if (froze) resumedAt = now;
      const { lowered, bounces, depth, paddle, width } = game;
      let crushed = false;
      const ease = Math.min(1, 0.1 + Math.max(0, now - resumedAt) / EASE);
      const events = game.advance(seconds * ease * (options.slow ? SLOW : 1));
      for (let i = 0; i < events.length; i += 3) {
        const [what, which, left] = events.subarray(i, i + 3);
        if (what === 3) play("paddle", bounce(which));
        else if (what === 2) caught(which, width);
        else if (what === 4) crushed = true;
        else hit(what ? movers : bricks, which, left);
      }
      if (!game.flying) stopped(paddle, crushed ? depth : null);
      else if (game.bounces !== bounces) drawTop();
      if (game.lowered > lowered && !done()) announce("The bricks came down");
      if (now - savedAt > SAVE_EVERY) persist();
    }
    place();
    wake();
  }

  /** Say what it was, for long enough to learn the symbols. `width` is how wide the paddle was. */
  function caught(power: number, width: number) {
    const { name } = POWERS[power];
    play("catch");
    say(name);
    clearTimeout(naming);
    naming = window.setTimeout(() => {
      if ($(".message p").textContent === name) say("");
    }, 2000);
    paint();
    // The paddle takes on the gem's color for a moment.
    const bar = paddleEl.firstElementChild as HTMLElement;
    bar.className = `g${power}`;
    bar.animate([{ background: "var(--gem)" }, { background: "var(--gem)", offset: 0.4 }, {}], { duration: 600 });
    if (reducedMotion()) return;
    const from = game.width > width ? `scaleX(${width / game.width})` : "scaleY(1.6)";
    bar.animate([{ transform: from }, { transform: "none" }], { duration: 220, easing: "ease-out" });
  }
  let naming = 0;

  /** The ball was lost, or the board is finished. `from` is where the paddle was. If a brick went
      past the line, `depth` is how far down they all were. */
  function stopped(from: number, depth: number | null) {
    // Whatever was steering has to be let go and pressed again, so it doesn't aim or launch.
    press = null;
    held.clear();
    aim = 0;
    report();
    play(game.solved ? "win" : "lost");
    if (game.over) announce(`Game over. ${game.points.toLocaleString()} points`);
    if (!done()) {
      if (depth !== null) {
        say("Over the line");
        const at = (y: number) => ({ transform: `translate(0, ${u(y)})` });
        if (!reducedMotion()) wall.animate([at(depth), at(game.depth)], { duration: 450, easing: "ease-in-out" });
      }
      announce(`Ball lost. ${game.balls} left`);
      if (!reducedMotion()) {
        const at = (x: number) => ({ transform: `translate(${u(x - game.width / 2)}, ${u(PADDLE_Y)})` });
        paddleEl.animate([at(from), at(game.paddle)], { duration: 200, easing: "ease-out" });
      }
      if (!reducedMotion()) ballEls[0].firstElementChild!.animate([{ transform: "scale(0)" }, { transform: "none" }], { duration: 220, easing: "cubic-bezier(.34, 1.56, .64, 1)" });
    }
    paint();
    persist();
  }

  const turn = (degrees: number) => (aim = Math.max(-LIMIT, Math.min(LIMIT, degrees)));
  function launch() {
    if (!game.launch(aim ?? 0)) return;
    play("paddle");
    say("");
    paint();
    wake();
  }
  function pause() {
    if (!live()) return;
    paused = true;
    announce("Paused");
    paint();
    persist();
  }
  function resume() {
    if (!paused) return;
    paused = false;
    last = 0;
    resumedAt = performance.now();
    announce("Resumed");
    paint();
    wake();
  }

  /* ---------- Pointer ---------- */
  // To launch, press or drag to aim, and let go. Letting go below the ball calls it off.
  // After that a mouse takes the paddle with it, and a finger can press anywhere on the
  // board, out of the way of the ball: the paddle moves the way it does, and further.
  // The pad below a phone's board moves the paddle just the same. It's all below the ball,
  // so there, dragging sideways turns the aim, and sliding off its top or bottom calls it off.
  let press: { id: number; x: number; onPad: boolean; aim: number } | null = null;

  function follow(e: PointerEvent) {
    const r = boardEl.getBoundingClientRect();
    if (!game.flying && press?.onPad) {
      const p = pad.getBoundingClientRect();
      press.aim = turn(press.aim + ((e.clientX - press.x) / p.width) * 2 * LIMIT);
      if (e.clientY < p.top || e.clientY > p.bottom) aim = null;
    } else if (!game.flying) {
      const [ballX, ballY] = game.inPlay();
      const x = ((e.clientX - r.left) / r.width) * WIDTH - ballX;
      const y = ((e.clientY - r.top) / r.width) * WIDTH - TOP - ballY;
      if (y < 0) turn((Math.atan2(x, -y) * 180) / Math.PI);
      else aim = null;
    } else if (e.pointerType === "mouse" && !press?.onPad) game.steer(((e.clientX - r.left) / r.width) * WIDTH);
    else if (press) game.steer(game.paddle + ((e.clientX - press.x) / r.width) * WIDTH * REACH);
    if (press) press.x = e.clientX;
    if (!frameId) place();
  }

  function onDown(this: HTMLElement, e: PointerEvent) {
    if ((e.target as Element).closest("button")) return;
    if (press || e.button !== 0 || !e.isPrimary) return;
    this.setPointerCapture(e.pointerId);
    press = { id: e.pointerId, x: e.clientX, onPad: this === pad, aim: aim ?? 0 };
    pad.classList.toggle("on", press.onPad);
    resume();
    if (!done()) follow(e);
  }
  // On the whole screen, so a mouse can overshoot the board.
  screen.addEventListener("pointermove", (e) => {
    if (press ? press.id !== e.pointerId : e.pointerType !== "mouse") return;
    if (!paused && !done() && !dialog.open) follow(e);
    else if (press) press.x = e.clientX;
  });
  function onUp(e: PointerEvent) {
    pad.classList.remove("on");
    if (press?.id !== e.pointerId) return;
    const { onPad } = press;
    press = null;
    if (aim !== null) launch();
    // A mouse goes on aiming. A finger has left.
    else if (onPad || e.pointerType !== "mouse") aim = 0;
    if (!frameId) place();
  }
  function onCancel(e: PointerEvent) {
    pad.classList.remove("on");
    if (press?.id !== e.pointerId) return;
    press = null;
    aim = 0;
    if (!frameId) place();
  }
  for (const el of [stage, pad]) {
    el.addEventListener("pointerdown", onDown);
    el.addEventListener("pointerup", onUp);
    el.addEventListener("pointercancel", onCancel);
  }

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".rb-panel"), $(".rb-over")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
    if (target === dialog) return dialog.close(); // the backdrop
    if (target.closest("[data-appearance]")) return away();
    const t = target.closest<HTMLElement>("[data-act], [data-level]");
    if (!t) return;
    if (t.dataset.level) return newGame(Number(t.dataset.level));
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options":
        pause();
        held.clear();
        dialog.showModal();
        break;
      case "close": dialog.close(); break;
      case "pause": paused ? resume() : pause(); break;
      case "restart":
        dialog.close();
        restart();
        break;
      case "new":
        dialog.close();
        newGame();
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, paint);

  /* ---------- Keyboard ---------- */
  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey || e.metaKey || e.ctrlKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if ((k === " " || k === "Enter") && (e.target as Element).closest?.("button")) return;
    fine = e.shiftKey;
    if (k === "ArrowLeft" || k === "ArrowRight") {
      // One held since before the ball was lost doesn't start aiming the next.
      if (!e.repeat) held.add(k);
      wake();
      return e.preventDefault();
    }
    if (e.repeat) return;
    switch (k) {
      case " ":
      case "Enter":
        if (paused) resume();
        else if (game.flying) pause();
        else if (game.over) newGame();
        else if (game.solved) nextBoard();
        else launch();
        break;
      case "n": newGame(); break;
      case "Escape": pause(); break;
      default: return;
    }
    e.preventDefault();
  }
  function onKeyUp(e: KeyboardEvent) {
    fine = e.shiftKey;
    if (held.delete(e.key) && !game.flying && !done()) {
      const degrees = Math.round(aim ?? 0);
      announce(degrees ? `${Math.abs(degrees)}° ${degrees < 0 ? "left" : "right"}` : "Straight up");
    }
  }
  document.addEventListener("keydown", onKey);
  document.addEventListener("keyup", onKeyUp);

  /* ---------- Looking away ---------- */
  function away() {
    held.clear();
    pause();
  }
  const onHidden = () => document.hidden && away();
  window.addEventListener("blur", away);
  window.addEventListener("pagehide", away);
  document.addEventListener("visibilitychange", onHidden);

  /* ---------- Start ---------- */
  function restore(): Rubble | undefined {
    try {
      return Rubble.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }
  const saved = restore();
  if (saved?.solved) {
    open(saved.next(...randomSeed()));
    saved.free();
  } else {
    open(saved ?? new Rubble(0, ...randomSeed()));
  }

  return () => {
    persist();
    clearTimeout(naming);
    cancelAnimationFrame(frameId);
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", away);
    window.removeEventListener("pagehide", away);
    document.removeEventListener("visibilitychange", onHidden);
    game.free();
  };
}
