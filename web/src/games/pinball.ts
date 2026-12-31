import "./pinball.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { play } from "../sound";
import { bindOptions, loadOptions, optionsHtml, store } from "../ui";
import { Pinball, randomSeed } from "../wasm";

// The first step of issue 67: one plain table, to get the feel right. There are no points yet,
// and a lost ball only goes back to the plunger.

const SAVE_KEY = "dally.pinball.v1";
const OPTIONS_KEY = "dally.pinball.options";

// As in the Rust core. Lengths are in tenths of the table's width.
const WIDTH = 10;
const HEIGHT = 18;
const FLIPPER_LENGTH = 1.6;
const FLIPPER_ENDS = [0.28, 0.16];
/** How far a flipper's end is below level at rest, in degrees. */
const FLIPPER_REST = 28;

/** How far a finger pulls the plunger all the way back. */
const PULL_LENGTH = 3.2;
/** How far it goes before that's what it's doing, in pixels. Until then, it could be a tap on a flipper. */
const PULL_STARTS = 10;
/** How far the plunger itself goes. */
const PLUNGER_TRAVEL = 1.3;
/** Seconds for a key to pull it all the way. */
const KEY_PULL = 0.9;
/** The least pull that counts as one. */
const LEAST_PULL = 0.03;

/** Of the usual speed, with the option on. */
const SLOW = 0.7;
/** The most seconds a frame can count for, so a hitch slows the ball rather than losing it. */
const LONGEST_FRAME = 0.05;
/** Milliseconds for the ball to get back up to speed after a pause, so there's time to reach it. */
const EASE = 1000;
/** Milliseconds between saves while the ball is in motion. */
const SAVE_EVERY = 2000;
/** The slowest that running into a wall makes a sound. */
const LOUD_KNOCK = 9;

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const OPTIONS = {
  slow: { label: "Slower ball", on: reducedMotion() },
};

const KEYS = [
  ["← / →", "Flippers"],
  ["↓ or Space", "Hold to pull the plunger, let go to launch"],
  ["Esc or P", "Pause or resume"],
];

/** A flipper that turns around 0, 0 and points right. */
export const flipperPath = (() => {
  const [big, small] = FLIPPER_ENDS;
  const lean = (big - small) / FLIPPER_LENGTH;
  const level = Math.sqrt(1 - lean * lean);
  const at = (x: number, r: number, side: number) => `${(x + r * lean).toFixed(3)} ${(side * r * level).toFixed(3)}`;
  return `M${at(0, big, -1)}L${at(FLIPPER_LENGTH, small, -1)}A${small} ${small} 0 0 1 ${at(FLIPPER_LENGTH, small, 1)}L${at(0, big, 1)}A${big} ${big} 0 1 1 ${at(0, big, -1)}z`;
})();

/** Numbers in groups of `size`. */
const groups = (numbers: Float64Array, size: number) => Array.from({ length: numbers.length / size }, (_, i) => [...numbers.subarray(i * size, (i + 1) * size)]);

/** A length, as CSS. */
const u = (n: number) => `${n * 10}cqw`;

export function mountPinball(root: HTMLElement): () => void {
  const saved = (() => {
    try {
      return Pinball.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  })();
  const game = saved ?? new Pinball(...randomSeed());

  /* ---------- Table ---------- */
  const arc = ([x, y, r, from, to]: number[]) => {
    const end = (degrees: number) => `${x + r * Math.cos((degrees * Math.PI) / 180)} ${y + r * Math.sin((degrees * Math.PI) / 180)}`;
    return `M${end(from)}A${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${end(to)}`;
  };
  const line = ([ax, ay, bx, by]: number[]) => `M${ax} ${ay}L${bx} ${by}`;
  const flippers = groups(game.flippers(), 3);
  const slings = groups(game.slings(), 6);

  root.innerHTML = `
    <main class="screen game pinball">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Pinball</h1>
        <button class="btn ghost" data-act="pause"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="pb-play">
        <div class="pb-board" role="application" tabindex="0" aria-label="Pinball table">
          <svg class="pb-table" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">
            <path class="gate" d="${groups(game.gates(), 4).map(line).join("")}"/>
            ${slings.map(([ax, ay, bx, by, cx, cy]) => `<path class="sling" d="M${ax} ${ay}L${bx} ${by}L${cx} ${cy}z"/>`).join("")}
            <path class="wall" d="${groups(game.lines(), 4).map(line).join("")}${groups(game.arcs(), 5).map(arc).join("")}"/>
          </svg>
          ${slings
            .map(([ax, ay, bx, by]) => {
              const turn = (Math.atan2(by - ay, bx - ax) * 180) / Math.PI;
              return `<div class="pb-kicker" style="left:${u(ax)};top:${u(ay)};width:${u(Math.hypot(bx - ax, by - ay))};transform:rotate(${turn}deg)"><i></i></div>`;
            })
            .join("")}
          ${groups(game.bumpers(), 3)
            .map(([x, y, r]) => `<div class="pb-bumper" style="left:${u(x - r)};top:${u(y - r)};width:${u(2 * r)}"><i></i></div>`)
            .join("")}
          <div class="pb-plunger"><i></i></div>
          <div class="pb-hint" aria-hidden="true"><svg viewBox="0 0 12 16"><path d="M6 1.5V14M1.5 9.5L6 14l4.5-4.5"/></svg></div>
          ${flippers.map(([x, y]) => `<svg class="pb-flipper" style="left:${u(x)};top:${u(y)}" viewBox="0 0 1 1" aria-hidden="true"><path d="${flipperPath}"/></svg>`).join("")}
          <div class="pb-ball"></div>
          <div class="pb-veil"><span>${icons.play}</span></div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, "", KEYS)}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const all = (sel: string) => [...root.querySelectorAll<HTMLElement>(sel)];
  const screen = $(".pinball");
  const area = $(".pb-play");
  const board = $(".pb-board");
  const ballEl = $(".pb-ball");
  const plunger = $(".pb-plunger");
  const pauseBtn = $<HTMLButtonElement>(`[data-act="pause"]`);
  const dialog = $<HTMLDialogElement>(".options");
  const flipperEls = all(".pb-flipper");
  const bumperEls = all(".pb-bumper i");
  const kickerEls = all(".pb-kicker i");
  const announce = (text: string) => ($(".announce").textContent = text);
  const options = loadOptions(OPTIONS_KEY, OPTIONS);

  /** Only while the ball is in motion: at rest, there's nothing to pause. */
  let paused = !game.waiting;
  /** How far back the plunger is, from 0 to 1. */
  let pull = 0;

  /** Only what moves, so it can run every frame. */
  function place() {
    const [x, y] = game.ball();
    ballEl.style.transform = `translate(${u(x)}, ${u(y)})`;
    flipperEls.forEach((el, i) => {
      const right = flippers[i][2] === 1;
      el.style.transform = `scaleX(${right ? -1 : 1}) rotate(${FLIPPER_REST - game.raised(right)}deg)`;
    });
    plunger.style.transform = `translateY(${u(pull * PLUNGER_TRAVEL)})`;
    board.classList.toggle("ready", game.waiting && !pull);
  }

  function paint() {
    board.classList.toggle("paused", paused);
    const [icon, label] = paused ? [icons.play, "Resume"] : [icons.pause, "Pause"];
    pauseBtn.disabled = game.waiting;
    pauseBtn.innerHTML = icon;
    pauseBtn.title = `${label} (Esc)`;
    pauseBtn.setAttribute("aria-label", label);
    place();
  }

  /** Something kicked the ball. It swells rather than lights up, so quick hits don't flash. */
  function swell(el: HTMLElement, to: string) {
    if (!reducedMotion()) el.animate([{ transform: to }, { transform: "none" }], { duration: 180, easing: "ease-out" });
  }

  let savedAt = 0;
  function persist() {
    savedAt = performance.now();
    store(SAVE_KEY, toB64(game.save()));
  }

  /* ---------- Time ---------- */
  let frameId = 0;
  let last = 0;
  let resumedAt = -Infinity;

  /** Keep frames coming while something is in motion. */
  function wake() {
    if (!frameId && !paused && (!game.still || keyPull)) frameId = requestAnimationFrame(frame);
    else if (!frameId) last = 0;
  }

  function frame(now: number) {
    frameId = 0;
    const seconds = last ? Math.min((now - last) / 1000, LONGEST_FRAME) : 0;
    last = now;
    if (!paused) {
      if (keyPull && game.waiting) pull = Math.min(1, pull + seconds / KEY_PULL);
      const ease = Math.min(1, 0.1 + Math.max(0, now - resumedAt) / EASE);
      const flying = !game.waiting;
      const events = game.advance(seconds * ease * (options.slow ? SLOW : 1));
      for (let i = 0; i < events.length; i += 2) happened(events[i], events[i + 1]);
      if (flying && game.waiting) returned();
      if (flying && now - savedAt > SAVE_EVERY) persist();
    }
    place();
    wake();
  }

  function happened(what: number, which: number) {
    if (what === 0) {
      play("paddle", [1, 1.25, 1.5][which % 3]);
      swell(bumperEls[which], "scale(1.22)");
    } else if (what === 1) {
      play("tap");
      swell(kickerEls[which], "scaleY(2.6)");
    } else if (what === 2) {
      if (which > LOUD_KNOCK) play("note", 0.6);
    } else {
      play("lost");
      announce("Ball lost");
    }
  }

  /** The ball is back on the plunger. */
  function returned() {
    // A finger that's already down pulls from where it is now, and a key has to be pressed again.
    presses.forEach((p) => (p.from = p.y));
    keyPull = false;
    paint();
    persist();
  }

  function launch() {
    const pulled = pull;
    pull = 0;
    if (pulled >= LEAST_PULL && game.launch(pulled)) {
      play("shoot");
      paint();
    }
    place();
    wake();
  }

  function pause() {
    if (paused || game.waiting) return;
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
    steer();
    paint();
    wake();
  }

  /* ---------- Flippers ---------- */
  // Each half of the screen is a flipper, with as many fingers as it takes. While the ball waits,
  // dragging down pulls the plunger instead.
  interface Press {
    right: boolean;
    /** Where the pull is measured from. */
    from: number;
    y: number;
    pulling: boolean;
  }
  const presses = new Map<number, Press>();
  const held = { ArrowLeft: false, ArrowRight: false };
  let keyPull = false;
  const up = [false, false];

  /** Tell the game which flippers are held. */
  function steer() {
    [false, true].forEach((right, i) => {
      const now = held[right ? "ArrowRight" : "ArrowLeft"] || [...presses.values()].some((p) => p.right === right && !p.pulling);
      if (now && !up[i]) play("stick");
      up[i] = now;
      game.flip(right, now);
    });
    wake();
  }

  area.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    area.setPointerCapture(e.pointerId);
    const r = board.getBoundingClientRect();
    presses.set(e.pointerId, { right: e.clientX > r.left + r.width / 2, from: e.clientY, y: e.clientY, pulling: false });
    if (paused) resume();
    else steer();
  });
  area.addEventListener("pointermove", (e) => {
    const press = presses.get(e.pointerId);
    if (!press) return;
    press.y = e.clientY;
    if (!game.waiting || paused) return;
    const down = press.y - press.from - PULL_STARTS;
    if (!press.pulling && down > 0 && ![...presses.values()].some((p) => p.pulling)) {
      press.pulling = true;
      steer();
    }
    if (!press.pulling) return;
    pull = Math.max(0, Math.min(1, down / ((PULL_LENGTH / WIDTH) * board.clientWidth)));
    if (!frameId) place();
  });
  function release(e: PointerEvent) {
    const press = presses.get(e.pointerId);
    if (!presses.delete(e.pointerId) || paused) return;
    steer();
    if (!press!.pulling) return;
    if (e.type === "pointercancel") pull = 0;
    launch();
  }
  area.addEventListener("pointerup", release);
  area.addEventListener("pointercancel", release);

  // Clicking controls shouldn't take focus: Space would then press the button again.
  $(".topbar").addEventListener("mousedown", (e) => e.preventDefault());

  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
    if (target === dialog) return dialog.close(); // the backdrop
    if (target.closest("[data-appearance]")) return away();
    switch (target.closest<HTMLElement>("[data-act]")?.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options":
        away();
        dialog.showModal();
        break;
      case "close": dialog.close(); break;
      case "pause": paused ? resume() : pause(); break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, () => {});

  /* ---------- Keyboard ---------- */
  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey || e.metaKey || e.ctrlKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (k === " " && (e.target as Element).closest?.("button")) return;
    if (!["ArrowLeft", "ArrowRight", "ArrowDown", " ", "Escape", "p"].includes(k)) return;
    e.preventDefault();
    if (e.repeat) return;
    if (k === "ArrowLeft" || k === "ArrowRight") {
      held[k] = true;
      if (paused) resume();
      else steer();
    } else if (k === "ArrowDown" || k === " ") {
      if (paused) return resume();
      keyPull = game.waiting;
      wake();
    } else if (paused) resume();
    else pause();
  }
  function onKeyUp(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      held[e.key] = false;
      if (!paused) steer();
    } else if ((e.key === "ArrowDown" || e.key === " ") && keyPull) {
      keyPull = false;
      launch();
    }
  }
  document.addEventListener("keydown", onKey);
  document.addEventListener("keyup", onKeyUp);

  /* ---------- Looking away ---------- */
  /** Nothing is held any more. If the ball is in motion, the flippers stay as they are until it is again. */
  function away() {
    presses.clear();
    held.ArrowLeft = held.ArrowRight = keyPull = false;
    pull = 0;
    pause();
    if (!paused) steer();
    place();
  }
  const onHidden = () => document.hidden && away();
  window.addEventListener("blur", away);
  window.addEventListener("pagehide", away);
  document.addEventListener("visibilitychange", onHidden);

  /* ---------- Start ---------- */
  paint();
  if (!paused) steer();

  return () => {
    persist();
    cancelAnimationFrame(frameId);
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", away);
    window.removeEventListener("pagehide", away);
    document.removeEventListener("visibilitychange", onHidden);
    game.free();
  };
}
