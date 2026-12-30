import "./windfall.css";
import { appearanceButton } from "../appearance";
import { bubble, colorName } from "../bubble-sets";
import { critter, critterColor, Crowd, hasCritters, type Sight } from "../bubble-sets/critters";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { blast, sideways, slices } from "../marks";
import { play } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Windfall, type WindfallShot } from "../wasm";

// No timer, and no record of past boards: only the one in play is saved, with its points.

const LEVELS = ["Easy", "Medium", "Hard"];
const SAVE_KEY = "dally.windfall.v1";
const OPTIONS_KEY = "dally.windfall.options";

// The board's geometry, as in the Rust core. Lengths are in bubbles.
const WIDTH = 10;
const HEIGHT = 12.7;
/** The ceiling, above the first row until it's lowered. */
const CEILING = 0.5;
const ROW_HEIGHT = Math.sqrt(3) / 2;
const SHOOTER = { x: WIDTH / 2, y: 12.1 };
const NEXT = { x: 3.2, y: 12.12 };
/** The line between the last row and the bubbles in hand. */
const FLOOR = 11.45;
const LIMIT = 80;
/** Bubbles a second. */
const SPEED = 28;

/** Only the first level shows where the bubble will land. On the others, the line has to do. */
const GHOST_LEVEL = 0;

const OPTIONS = {
  endless: { label: "Endless", on: false },
  critters: { label: "Critters", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};
/** Whether there are critters on the board, for the home screen's picture to match. */
export const windfallCritters = () => hasCritters && loadOptions(OPTIONS_KEY, OPTIONS).critters;

const KEYS = [
  ["← / →", "Aim"],
  ["Shift+← / →", "Aim finely"],
  ["Space", "Shoot"],
  ["S", "Swap"],
  ["U / R", "Undo / redo"],
  ["1 to 5", "Load a power-up"],
  ["H", "Hint"],
  ["N", "New board"],
  ["Esc", "Dismiss"],
];

/** Power-ups, by their numbers as bubbles in the Rust core. The marks are drawn from the middle. */
const POWERS: Record<number, { name: string; mark: string }> = {
  11: { name: "Bomb", mark: blast },
  12: { name: "Matches any color", mark: slices },
  13: { name: "Clears a row", mark: sideways },
  14: { name: "Clears a color", mark: `<path class="mark" d="M0-34C9-18 22-6 22 9A22 22 0 01-22 9C-22-6-9-18 0-34z"/>` },
};
/** With these, `bubble` draws power-ups too. */
const coins = Object.entries(POWERS)
  .map(([k, { mark }]) => `<symbol id="bubble-${k}" class="wf-coin" viewBox="-50 -50 100 100" overflow="visible"><circle class="disc" r="46"/><circle class="rim" r="40"/>${mark}</symbol>`)
  .join("");
const legend = `<ul class="wf-legend" role="list">${Object.entries(POWERS)
  .map(([k, { name }]) => `<li><svg viewBox="-.5 -.5 1 1" aria-hidden="true">${bubble(Number(k), 0, 0)}</svg>${name}</li>`)
  .join("")}</ul>`;

/** Degrees that the line turns for each pixel across the dial: less for a slow drag, so it can be exact. */
const TURN_SLOW = 0.12;
const TURN_FAST = 0.6;
/** A drag this fast, in pixels a millisecond, turns it the most. */
const FAST = 0.8;
/** Pixels that the dial's marks move for each degree. They stay under a slow finger, and spin ahead of a fast one. */
const DIAL_SCALE = 1 / TURN_SLOW;
/** Degrees between its longer marks, where they repeat. */
const DIAL_REPEAT = 10;

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const clampAim = (degrees: number) => Math.max(-LIMIT, Math.min(LIMIT, degrees));
const pairs = (list: Uint32Array) => Array.from({ length: list.length / 2 }, (_, i) => [list[2 * i], list[2 * i + 1]]);

const center = (cell: number) => {
  const row = Math.floor(cell / WIDTH);
  return { x: (cell % WIDTH) + 0.5 + (row % 2) / 2, y: row * ROW_HEIGHT + 0.5 };
};

/** Copy a shot out of the Rust core's memory. */
function read(shot: WindfallShot) {
  const { path, cell, clears, popped, dropped, freed, points: gained } = shot;
  shot.free();
  const points = Array.from({ length: path.length / 2 }, (_, i) => ({ x: path[2 * i], y: path[2 * i + 1] }));
  return { points, cell, clears, popped: [...popped], dropped: [...dropped], freed: pairs(freed), gained };
}

interface Hint {
  degrees: number;
  swap: boolean;
  /** The power-up it's for, or 0. */
  power: number;
}

export function mountWindfall(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})" aria-label="${label}">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game windfall">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Windfall</h1>
        <div class="segmented" role="group" aria-label="New board by level">
          ${LEVELS.map((name, i) => `<button data-level="${i}" title="New ${name.toLowerCase()} board">${name}</button>`).join("")}
        </div>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="wf-play">
        <div class="wf-stage">
          <svg class="wf-board" viewBox="0 ${-CEILING} ${WIDTH} ${HEIGHT + CEILING}" role="application" tabindex="0" aria-label="Windfall board">
            <g class="wf-glow"><circle class="wf-light" fill="url(#wf-light)"/><defs>
              <radialGradient id="wf-light"><stop offset=".35" stop-opacity="0"/><stop offset=".7" stop-opacity=".6"/><stop offset="1" stop-opacity="0"/></radialGradient>
              ${coins}
            </defs></g>
            <path class="wf-floor" d="M0 ${FLOOR}H${WIDTH}"/>
            <g class="wf-hung"></g>
            <g class="wf-ceiling"></g>
            <g class="wf-aim hinted"></g>
            <g class="wf-aim live"></g>
            <g class="wf-tray"></g>
            <g class="wf-moving"></g>
            <g class="wf-gains"></g>
          </svg>
        </div>
        <div class="wf-panel">
          ${messageHtml}
          <div class="wf-coins" role="group" aria-label="Power-ups"></div>
          <div class="wf-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("swap", icons.swap, "Swap", "S")}
            ${tool("hint", icons.hint + icons.play, "Hint", "H")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
          <div class="pad wf-dial" aria-hidden="true"><div><i style="--repeat:${DIAL_REPEAT * DIAL_SCALE}px"></i></div>${icons.back}${icons.back}</div>
          <div class="wf-fire">
            ${tool("swap", icons.swap, "Swap", "S")}
            <button class="btn primary" data-act="fire" title="Fire (Space)">Fire</button>
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, `<button class="btn" data-act="restart">Start over</button><button class="btn phone" data-act="new">New board</button>${legend}`, KEYS)}
    </main>`;

  const $ = <T extends Element>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $<HTMLElement>(".windfall");
  const stage = $<HTMLElement>(".wf-stage");
  const boardEl = $<SVGSVGElement>(".wf-board");
  const dial = $<HTMLElement>(".wf-dial");
  const marks = $<HTMLElement>(".wf-dial i");
  const coinsEl = $<HTMLElement>(".wf-coins");
  const [ceiling, hung, hintLine, aimLine, tray, moving, gains] = [
    ".wf-ceiling", ".wf-hung", ".wf-aim.hinted", ".wf-aim.live", ".wf-tray", ".wf-moving", ".wf-gains",
  ].map((sel) => $<SVGGElement>(sel));
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn, fireBtn] = ["undo", "redo", "hint", "fire"].map(button);
  // Phones have their own, beside Fire.
  const swapBtns = root.querySelectorAll<HTMLButtonElement>('[data-act="swap"]');

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  if (!hasCritters) $("[data-option=critters]").closest("label")!.remove();
  const withCritters = () => options.critters && hasCritters;
  const bubbleName = (k: number) => POWERS[k]?.name ?? (withCritters() ? critterColor(k) : colorName(k));
  /**
   * A bubble on the board, or a critter in its place. `who` keeps a critter itself from one drawing to
   * the next: its cell, or "first", "second", "shot", "ghost", or "hint". `above` is how far down
   * whatever it's drawn in has moved.
   */
  const piece = (k: number, x: number, y: number, who: string | number, size = 1, above = 0) =>
    withCritters() && k && !(k in POWERS) ? critter(k, x, y, size, who, { x, y: y + above }) : bubble(k, x, y, size);
  const crowd = new Crowd(boardEl);
  /** Where the bubble in the air is, for the critters to watch. */
  let flying: (() => Sight) | null = null;
  let game!: Windfall;
  /** Where the player is aiming, while they are. `line` is what shows. */
  let aim: number | null = null;
  /** Where the dial is set. It stays there between shots. */
  let dialed = 0;
  let hint: Hint | null = null;
  /** Skips to the end of the shot that's still moving. */
  let settle: (() => void) | null = null;

  /* ---------- Board ---------- */
  /** How far down the first row is. It starts out of sight, above the ceiling. */
  const drop = (down = game.down) => down * ROW_HEIGHT;
  /** A cell's row as the player sees it, from 1. */
  const rowName = (cell: number, down = game.down) => Math.floor(cell / WIDTH) + 1 + Math.min(0, down);

  /** The ceiling, with a mark for each shot until everything comes down again. */
  function drawCeiling(down: number, since: number) {
    const { pace } = game;
    const marks = Array.from({ length: pace }, (_, i) => {
      const x = WIDTH / 2 + (i - (pace - 1) / 2) * 0.6;
      return `<circle${i < since ? ` class="on"` : ""} cx="${x}" cy="${-CEILING / 2}" r=".12"/>`;
    });
    const height = drop(Math.max(0, down));
    ceiling.setAttribute("transform", `translate(0 ${height})`);
    ceiling.innerHTML = `<rect y="${-CEILING - height}" width="${WIDTH}" height="${CEILING + height}"/>${marks.join("")}`;
    ceiling.classList.toggle("last", pace > 0 && since === pace - 1);
    ceiling.classList.toggle("more", down < 0);
  }

  const still = () => [hung, ceiling].forEach((el) => el.getAnimations().forEach((a) => a.cancel()));

  /** Move everything from where it was, or shake it when one more shot would bring it down. */
  function bringDown(from: number, shake = false) {
    still();
    const { down } = game;
    if ((from === down && !shake) || reducedMotion()) return;
    crowd.shake();
    const at = (x: number, y: number) => ({ transform: `translate(${x}px, ${y}px)` });
    for (const [el, was, now] of [[hung, drop(from), drop(down)], [ceiling, drop(Math.max(0, from)), drop(Math.max(0, down))]] as const) {
      if (from !== down) el.animate([at(0, was), at(0, now)], { duration: 200 + 60 * Math.abs(down - from), easing: "cubic-bezier(.4, 0, .6, 1)" });
      else el.animate([0, -0.07, 0.07, -0.05, 0.05, 0].map((x) => at(x, now)), { duration: 280 });
    }
  }

  /**
   * What the crowd knows a cell's critter by. An endless game puts rows in at the top, which moves every
   * cell's number along, so this leaves those out.
   */
  const who = (cell: number, added = game.added) => cell - added * WIDTH;

  function drawHung(cells: Uint8Array, down: number, added = game.added) {
    hung.setAttribute("transform", `translate(0 ${drop(down)})`);
    hung.innerHTML = Array.from(cells, (k, i) => {
      const { x, y } = center(i);
      return piece(k, x, y, who(i, added), 1, drop(down));
    }).join("");
  }

  /** What goes next, and what's after it. A power-up goes before both colors. */
  function upNext(): [number, number] {
    const [first, second] = game.hand();
    return game.loaded ? [game.loaded, first] : [first, second];
  }

  /** Power-ups that can be loaded. The one that is, is on the board instead. */
  function spare() {
    const stash = [...game.stash()];
    if (game.loaded) stash.splice(stash.indexOf(game.loaded), 1);
    return stash;
  }

  /** These are off the board, where a thumb can reach them. `pointed` is the one a hint is for. */
  function drawCoins(stash: number[], pointed = 0) {
    const at = stash.indexOf(pointed);
    const html = stash
      .map((k, i) => {
        const { name } = POWERS[k];
        return `<button data-coin="${k}"${i === at ? ` class="hinted"` : ""} title="${name} (${i + 1})" aria-label="${name}"><svg viewBox="-.5 -.5 1 1" aria-hidden="true">${bubble(k, 0, 0)}</svg></button>`;
      })
      .join("");
    // Left alone if nothing changed, so one that's on its way there isn't cut short.
    if (coinsEl.dataset.now === `${stash},${at}`) return;
    coinsEl.dataset.now = `${stash},${at}`;
    coinsEl.innerHTML = html;
  }

  /** The newest ones come from the bubbles they were in. */
  function flyCoins(freed: number[][], down: number) {
    const board = boardEl.getBoundingClientRect();
    const unit = board.width / WIDTH;
    const coins = [...coinsEl.children].slice(-freed.length);
    freed.forEach(([cell], i) => {
      const to = coins[i]?.getBoundingClientRect();
      if (!to) return;
      const x = board.left + center(cell).x * unit - (to.left + to.width / 2);
      const y = board.top + (center(cell).y + drop(down) + CEILING) * unit - (to.top + to.height / 2);
      const size = unit / coins[i].firstElementChild!.getBoundingClientRect().width;
      coins[i].animate([{ transform: `translate(${x}px, ${y}px) scale(${size})` }, { transform: "none" }], { duration: 480, easing: "cubic-bezier(.5, 0, .3, 1)" });
    });
  }

  /** What's in hand, and the points. */
  function drawTray(now: number, next: number, points: number) {
    tray.innerHTML = `<rect y="${FLOOR}" width="${WIDTH}" height="${HEIGHT - FLOOR}"/>
      ${piece(next, NEXT.x, NEXT.y, now in POWERS ? "first" : "second", 0.72)}
      ${now && next ? `<path class="arrows" d="M3.74 12.12h.6m-.45-.15l-.15.15.15.15m.3-.3l.15.15-.15.15"/>` : ""}
      ${hint && !hint.power && (hint.swap || game.loaded) ? `<circle class="ring" cx="${NEXT.x}" cy="${NEXT.y}" r=".45"/>` : ""}
      ${piece(now, SHOOTER.x, SHOOTER.y, "first")}
      <text class="wf-points" x="9.6" y="12.32">${points.toLocaleString()}<tspan dx=".14">points</tspan></text>`;
  }

  /** Draw a line, and say where it ends. */
  function drawLine(line: SVGGElement, degrees: number | null, color: number, ghost: boolean): Sight | null {
    line.replaceChildren();
    if (degrees === null || !color) return null;
    const { points, cell } = read(game.aim(degrees));
    const end = points[points.length - 1];
    let html = `<polyline points="${points.map(({ x, y }) => `${x},${y}`).join(" ")}"/>`;
    if (cell >= 0 && ghost) {
      const x = center(cell).x;
      const y = center(cell).y + drop();
      html += `${piece(color, x, y, line === aimLine ? "ghost" : "hint")}<circle class="ring" cx="${x}" cy="${y}" r=".47"/>`;
    } else if (cell < 0) {
      html += `<path class="cross" d="M${end.x - 0.25} ${end.y - 0.25}l.5.5m0-.5l-.5.5"/>`;
    }
    line.innerHTML = html;
    line.classList.toggle("none", cell < 0);
    return end;
  }

  /** Where the hint's line ends. */
  let hinted: Sight | null = null;

  /** Where the aim line points. With a dial, there's always one, unless a hint has its own. */
  const line = () => aim ?? (dial.offsetWidth && !hint && !game.solved ? dialed : null);

  /** Only what aiming changes, so it keeps up with a finger. */
  function paintAim() {
    const at = line();
    const end = drawLine(aimLine, settle || boardEl.classList.contains("full") ? null : at, upNext()[0], game.level === GHOST_LEVEL);
    const set = at ?? dialed;
    marks.style.transform = `translateX(${(set % DIAL_REPEAT) * DIAL_SCALE}px)`;
    dial.classList.toggle("least", set <= -LIMIT);
    dial.classList.toggle("most", set >= LIMIT);
    crowd.watch(flying ?? end ?? hinted);
  }

  function paint() {
    // With no room left there's nothing to shoot, once the last shot has landed.
    const full = !settle && game.stuck;
    const [now, next] = full ? [0, 0] : upNext();
    boardEl.classList.toggle("full", full);
    dial.classList.toggle("off", full || game.solved);
    fireBtn.disabled = full || game.solved;
    drawCeiling(game.down, game.since);
    drawHung(game.board(), game.down);
    drawTray(now, next, game.points);
    drawCoins(full ? [] : spare(), hint?.power);
    hinted = drawLine(hintLine, hint?.degrees ?? null, hint?.power || game.hand()[hint?.swap ? 1 : 0], true);
    paintAim();

    const solved = game.solved;
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    swapBtns.forEach((b) => (b.disabled = now === next));
    hintBtn.disabled = solved || full;
    // A second press takes the shot.
    hintBtn.setAttribute("aria-label", hint ? "Shoot" : "Hint");
    screen.classList.toggle("hinting", hint !== null);
    // Not until the last bubbles have fallen.
    boardEl.classList.toggle("solved", solved && !settle);
    root.querySelectorAll<HTMLButtonElement>("[data-level]").forEach((b) =>
      b.setAttribute("aria-pressed", String(Number(b.dataset.level) === game.level)),
    );
    screen.classList.toggle("left", options.left);
  }

  /** Drop whatever was being pointed out. */
  function quiet() {
    hint = null;
    say("");
  }

  /** What to say about the board as it now is. */
  function report() {
    if (game.solved) {
      aim = null;
      say("Solved!", { label: "New board", run: () => newGame() });
    } else if (game.stuck) {
      say("No room left", { label: "Undo", run: undo });
    }
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function open(next: Windfall) {
    settle?.();
    still();
    gains.replaceChildren();
    crowd.clear();
    game?.free();
    game = next;
    // The switch says what's being played, even after going back to the last board.
    setOption("endless", game.endless);
    aim = null;
    dialed = 0;
    drag = null;
    press = null;
    dial.classList.remove("on");
    quiet();
    report();
    paint();
    persist();
  }

  function newGame(level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.solved ? game.save() : null;
    open(new Windfall(level, options.endless, ...randomSeed()));
    if (previous) {
      announce("New board");
      say("", {
        label: "Restore last board",
        run: () => {
          const old = Windfall.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- Moves ---------- */
  /** Name the power-ups a shot freed, for long enough to learn the marks. */
  function named(freed: number[][]) {
    if (!freed.length || game.solved || game.stuck) return;
    const names = freed.map(([, k]) => POWERS[k].name).join(", ");
    say(names);
    clearTimeout(naming);
    naming = window.setTimeout(() => {
      if ($(".message p").textContent === names) say("");
    }, 2000);
  }
  let naming = 0;

  /** The points a shot made, rising from where it landed. */
  function gain(points: number, x: number, y: number) {
    gains.innerHTML = `<text class="wf-gain" x="${Math.max(1.2, Math.min(WIDTH - 1.2, x))}" y="${Math.max(1.4, y)}">+${points.toLocaleString()}</text>`;
    const text = gains.firstElementChild!;
    text.animate(
      [{ transform: "none", opacity: 0 }, { opacity: 1, offset: 0.15 }, { opacity: 1, offset: 0.65 }, { transform: "translateY(-1px)", opacity: 0 }],
      { duration: 1000, easing: "ease-out" },
    ).onfinish = () => text.remove();
  }

  /** A win lights up the board from the last shot, all the way to the farthest corner. */
  function lightFrom(x: number, y: number) {
    const light = $<SVGCircleElement>(".wf-light");
    light.setAttribute("r", String(Math.hypot(Math.max(x, WIDTH - x), Math.max(y + CEILING, HEIGHT - y)) / 0.35));
    light.parentElement!.setAttribute("transform", `translate(${x} ${y})`);
  }

  function shoot(degrees: number) {
    settle?.();
    crowd.stir();
    if (game.solved) return;
    const color = upNext()[0];
    const coins = spare();
    const before = game.board();
    const { down, since, points, added } = game;
    const result = game.shoot(degrees);
    if (!result) return announce("No room there");
    const shot = read(result);
    /** Where `down` was, by how the rows are numbered now. */
    const from = down - (game.added - added);
    play("shoot");
    still();
    persist();
    quiet();
    if (!(color in POWERS)) {
      crowd.move("first", "shot");
      crowd.move("second", "first");
    }
    const [now, next] = upNext();
    const x = center(shot.cell).x;
    const y = center(shot.cell).y + drop(down);
    lightFrom(x, y);
    const last = game.pace > 0 && game.since === game.pace - 1;
    const landed = shot.clears ? `Cleared ${shot.clears}, ${shot.gained} points` : POWERS[color] ? "Cleared nothing" : `Row ${rowName(shot.cell, down)}, column ${(shot.cell % WIDTH) + 1}`;
    const above = game.down > from ? `. ${down < 0 ? "More bubbles" : "The ceiling"} came down` : last ? ". One more shot brings everything down" : "";
    announce(`${landed}${above}${now ? `. Next, ${bubbleName(now)}` : ""}`);

    const cleared = shot.popped.length + shot.dropped.length;
    /** The shot gets there. */
    const hit = () => {
      if (POWERS[color]?.name === "Bomb") play("burst");
      else play(!shot.clears ? "stick" : cleared < 6 ? "pop" : "pops");
      if (shot.freed.length) play("catch");
    };
    /** What it leads to, once everything has settled. */
    const after = () => {
      if (game.solved) play("win");
      else if (game.stuck) play("lost");
      else if (game.down > from) play("thud");
    };

    /** The one that was in the air has a place on the board. */
    const arrive = () => crowd.move("shot", who(shot.cell, added), { x, y });

    if (reducedMotion()) {
      arrive();
      hit();
      after();
      report();
      named(shot.freed);
      return paint();
    }

    let running: Animation[] = [];
    settle = () => {
      settle = null;
      flying = null;
      arrive();
      crowd.calm();
      after();
      running.forEach((a) => a.cancel());
      moving.replaceChildren();
      report();
      named(shot.freed);
      paint();
    };
    /** Go on once these finish, unless they were skipped. */
    const then = (animations: Animation[], next: () => void) => {
      running = animations;
      const mine = settle;
      Promise.all(animations.map((a) => a.finished)).then(
        () => settle === mine && next(),
        () => {},
      );
    };

    // Fly there, with the old board still up and the hand already moved along.
    paint();
    drawCeiling(down, since);
    drawHung(before, down, added);
    drawTray(now, next, points);
    drawCoins(coins);
    moving.innerHTML = `<g>${piece(color, 0, 0, "shot")}</g>`;
    const route = [...shot.points, { x, y }];
    const lengths = route.map((p, i) => (i ? Math.hypot(p.x - route[i - 1].x, p.y - route[i - 1].y) : 0));
    const total = lengths.reduce((a, b) => a + b);
    let gone = 0;
    const offsets = lengths.map((length) => Math.min(1, (gone += length) / total));
    const timing: KeyframeAnimationOptions = { duration: (total / SPEED) * 1000, fill: "forwards" };
    const flight = moving.firstElementChild!.animate(
      route.map((p, i) => ({ transform: `translate(${p.x}px, ${p.y}px)`, offset: offsets[i] })),
      timing,
    );
    flying = () => {
      const done = Math.min(1, Number(flight.currentTime ?? 0) / Number(timing.duration));
      const leg = Math.max(1, offsets.findIndex((offset, i) => i && offset >= done));
      const [from, to] = [route[leg - 1], route[leg]];
      const part = (done - offsets[leg - 1]) / (offsets[leg] - offsets[leg - 1] || 1);
      const [dx, dy] = [to.x - from.x, to.y - from.y];
      return { x: from.x + dx * part, y: from.y + dy * part, dx, dy };
    };
    crowd.watch(flying);
    // The ones in its way see it coming.
    crowd.alarm(shot.popped.map((i) => who(i, added)), Math.max(0, total / SPEED - 0.22));
    // It squishes to fit through gaps, longer the way it's going, and fills out again as it lands.
    const squish = (leg: number, across: number, along: number, offset: number) => {
      const turn = Math.atan2(route[leg].x - route[leg - 1].x, route[leg - 1].y - route[leg].y);
      return { transform: `rotate(${turn}rad) scale(${across}, ${along}) rotate(${-turn}rad)`, offset };
    };
    const { size } = game;
    const long = (1 + size) / 2;
    const legs = shot.points.length - 1;
    const shape = [squish(1, 1, 1, 0), squish(1, size, long, Math.min(0.5 / total, offsets[1]))];
    for (let leg = 1; leg <= legs; leg++) {
      if (leg > 1) shape.push(squish(leg, size, long, offsets[leg - 1]));
      shape.push(squish(leg, size, long, offsets[leg]));
    }
    shape.push(squish(legs, 1, 1, 1));
    const squeeze = moving.querySelector(".bubble")!.animate(shape, timing);

    then([flight, squeeze], () => {
      flying = null;
      crowd.watch({ x, y });
      arrive();
      crowd.bump(x, y);
      crowd.alarm(shot.dropped.map((i) => who(i, added)));
      hit();
      const land = () => {
        settle?.();
        bringDown(from, last);
      };
      const power = color in POWERS;
      if (!shot.clears && !power) return land();
      // Then the group pops outward from it, and what hung from them falls.
      drawHung(game.board(), from);
      if (shot.gained) gain(shot.gained, x, y);
      const loose = (i: number) => {
        const at = center(i);
        return piece(i === shot.cell ? color : before[i], at.x, at.y + drop(down), who(i, added));
      };
      const popped = power ? [shot.cell, ...shot.popped] : shot.popped;
      moving.innerHTML = [...popped, ...shot.dropped].map(loose).join("");
      const pieces = [...moving.querySelectorAll(".bubble")];
      const pops = popped.map((_, i) =>
        pieces[i].animate([{ transform: "scale(1)" }, { transform: "scale(1.2)", offset: 0.35 }, { transform: "scale(0)" }], {
          duration: 190,
          delay: Math.min(i * 22, 260),
          easing: "ease-in",
          fill: "both",
        }),
      );
      const falls = shot.dropped.map((_, i) =>
        pieces[popped.length + i].animate(
          [{ transform: "none", opacity: 1 }, { opacity: 1, offset: 0.5 }, { transform: "translateY(7px)", opacity: 0 }],
          { duration: 460, delay: 120 + (i % 5) * 18, easing: "cubic-bezier(.5, 0, .9, .6)", fill: "both" },
        ),
      );
      const effects = [...pops, ...falls];
      if (POWERS[color]?.name === "Bomb") {
        moving.insertAdjacentHTML("beforeend", `<g transform="translate(${x} ${y})"><circle class="wf-boom" r="2.4"/></g>`);
        effects.push(moving.lastElementChild!.firstElementChild!.animate([{ transform: "scale(.2)", opacity: 0.9 }, { transform: "none", opacity: 0 }], { duration: 320, easing: "ease-out", fill: "both" }));
      }
      // A power-up that was inside one shows itself, then leaves the board.
      const freed = game.solved ? [] : shot.freed;
      for (const [cell, k] of freed) {
        const at = center(cell);
        moving.insertAdjacentHTML("beforeend", bubble(k, at.x, at.y + drop(down)));
        effects.push(
          moving.lastElementChild!.firstElementChild!.animate([{ transform: "scale(0)" }, { transform: "scale(1.1)", offset: 0.5 }, { transform: "none" }], { duration: 400, fill: "both" }),
        );
      }
      then(effects, () => {
        land();
        flyCoins(freed, down);
      });
    });
  }

  /** Shoot along the line that's showing. */
  function fire() {
    // Skip to the end of the last shot, so a double tap doesn't take two.
    if (settle) return settle();
    const at = line();
    if (at !== null) shoot(at);
    else if (hint) nextHint();
  }

  function load(power: number) {
    settle?.();
    if (game.stuck || !game.loadPower(power)) return;
    quiet();
    play("note");
    announce(`Next, ${bubbleName(power)}`);
    paint();
    persist();
  }

  function swap() {
    settle?.();
    const held = game.loaded;
    if (game.stuck || !game.swap()) return;
    if (!held) crowd.swap("first", "second");
    quiet();
    report();
    play("note");
    announce(`Next, ${bubbleName(upNext()[0])}`);
    paint();
    persist();
  }

  function step(move: () => boolean) {
    settle?.();
    const { down, added } = game;
    if (!move()) return;
    const from = down - (game.added - added);
    play("undo");
    gains.replaceChildren();
    quiet();
    report();
    paint();
    bringDown(from);
    persist();
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  /* ---------- Hint ---------- */
  function nextHint() {
    settle?.();
    if (hint) {
      const { degrees, swap, power } = hint;
      game.follow(swap, power);
      return shoot(degrees);
    }
    const found = game.hint();
    if (!found) return;
    const [degrees, swap, power, clears, group] = found;
    hint = { degrees, swap: swap > 0, power };
    aim = null; // one line at a time
    const what = clears ? `Clears ${clears}` : group > 1 ? "Makes a pair" : "Out of the way";
    // A ring shows which bubble it's for.
    if (power !== game.loaded || hint.swap) announce(`With ${bubbleName(power || game.hand()[swap])}`);
    say(what, { label: "Shoot", run: nextHint }, {
      label: "Dismiss hint",
      dismiss: true,
      run: () => {
        quiet();
        report();
        paint();
      },
    });
    paint();
  }

  /* ---------- Pointer ---------- */
  // Press or drag on the board to aim, and let go to shoot. Letting go below the line
  // calls it off, and a press that starts and ends there swaps.
  // Phones have a dial below the board too. Dragging it turns the line from where it was, and
  // letting go leaves it there, so it can take as many drags as it needs. Fire shoots.
  let drag: { id: number; swap: boolean } | null = null;
  let press: { id: number; x: number; time: number } | null = null;

  /** The angle from the shooter to the pointer, or null below the line. */
  function angleAt(e: PointerEvent): number | null {
    const r = boardEl.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * WIDTH;
    const y = ((e.clientY - r.top) / r.height) * (HEIGHT + CEILING) - CEILING;
    if (y > FLOOR) return null;
    const degrees = (Math.atan2(x - SHOOTER.x, SHOOTER.y - y) * 180) / Math.PI;
    return clampAim(degrees);
  }
  function point(e: PointerEvent) {
    aim = game.solved ? null : angleAt(e);
    paintAim();
  }

  stage.addEventListener("pointerdown", (e) => {
    if (drag || press || e.button !== 0 || !e.isPrimary) return;
    settle?.();
    stage.setPointerCapture(e.pointerId);
    point(e);
    drag = { id: e.pointerId, swap: aim === null };
  });
  stage.addEventListener("pointermove", (e) => {
    if (drag ? drag.id !== e.pointerId : e.pointerType !== "mouse") return;
    point(e);
    if (drag && aim !== null) drag.swap = false;
  });
  stage.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const toSwap = drag.swap;
    drag = null;
    point(e);
    const at = aim;
    // A mouse goes on aiming. A finger has left.
    if (e.pointerType !== "mouse") aim = null;
    if (at !== null) {
      dialed = at;
      shoot(at);
    }
    else if (toSwap) swap();
    paintAim();
  });
  const leave = () => {
    drag = null;
    aim = null;
    paintAim();
  };
  stage.addEventListener("pointercancel", leave);
  stage.addEventListener("pointerleave", (e) => {
    if (!drag && e.pointerType === "mouse") leave();
  });

  dial.addEventListener("pointerdown", (e) => {
    if (drag || press || e.button !== 0 || !e.isPrimary) return;
    settle?.();
    if (dial.classList.contains("off")) return;
    dial.setPointerCapture(e.pointerId);
    dial.classList.add("on");
    press = { id: e.pointerId, x: e.clientX, time: e.timeStamp };
    dialed = aim ??= dialed;
    paintAim();
  });
  dial.addEventListener("pointermove", (e) => {
    if (press?.id !== e.pointerId) return;
    const by = e.clientX - press.x;
    const speed = Math.abs(by) / Math.max(1, e.timeStamp - press.time);
    Object.assign(press, { x: e.clientX, time: e.timeStamp });
    aim = dialed = clampAim(dialed + by * (TURN_SLOW + (TURN_FAST - TURN_SLOW) * Math.min(1, speed / FAST)));
    paintAim();
  });
  for (const event of ["pointerup", "pointercancel"] as const) {
    dial.addEventListener(event, (e) => {
      if (press?.id !== e.pointerId) return;
      press = null;
      dial.classList.remove("on");
    });
  }

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".wf-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
    if (target === dialog) return dialog.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-level], [data-coin]");
    if (!t) return;
    if (t.dataset.coin) return load(Number(t.dataset.coin));
    if (t.dataset.level) return newGame(Number(t.dataset.level));
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": dialog.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "swap": swap(); break;
      case "fire": fire(); break;
      case "hint": nextHint(); break;
      case "new":
        dialog.close();
        newGame();
        break;
      case "restart":
        dialog.close();
        step(() => game.restart());
        break;
    }
  });

  const setOption = bindOptions(dialog, OPTIONS_KEY, options, (name) => {
    settle?.();
    if (name !== "endless") return paint();
    dialog.close();
    newGame();
  });

  // Anything the player does keeps the critters up.
  for (const event of ["pointermove", "pointerdown"]) screen.addEventListener(event, () => crowd.stir());
  // Each theme's critters have their own eyes.
  const themes = new MutationObserver(() => {
    settle?.();
    paint();
  });
  themes.observe(document.documentElement, { attributeFilter: ["data-theme"] });

  /* ---------- Keyboard ---------- */
  function turn(by: number) {
    if (game.solved) return;
    // The first press only shows where it points.
    const at = line();
    aim = at === null ? 0 : clampAim(at + by);
    paintAim();
    const { cell, clears } = read(game.aim(aim));
    announce(cell < 0 ? "No room" : `Row ${rowName(cell)}, column ${(cell % WIDTH) + 1}${clears ? `, clears ${clears}` : ""}`);
  }

  function onKey(e: KeyboardEvent) {
    crowd.stir();
    if (dialog.open || e.altKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as Element).closest?.("button")) return;
    if (k === "ArrowLeft" || k === "ArrowRight") {
      turn((k === "ArrowLeft" ? -1 : 1) * (e.shiftKey ? 0.25 : 1.5));
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case " ":
      case "Enter":
        if (line() === null) turn(0);
        else shoot(line()!);
        break;
      case "s": swap(); break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        aim = null;
        paintAim();
        break;
      default:
        if (!/^[1-5]$/.test(k)) return;
        load(spare()[Number(k) - 1] ?? 0);
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  function restore(): Windfall | undefined {
    try {
      return Windfall.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }
  const saved = restore();
  open(saved && !saved.solved ? saved : new Windfall(saved?.level ?? 0, options.endless, ...randomSeed()));

  return () => {
    settle?.();
    clearTimeout(naming);
    crowd.stop();
    themes.disconnect();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
