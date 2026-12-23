import "./rubble.css";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Rubble } from "../wasm";

// No timer, score, or record of past boards: only the one in play is saved.

const LEVELS = ["Easy", "Medium", "Hard"];
const SAVE_KEY = "dally.rubble.v1";
const OPTIONS_KEY = "dally.rubble.options";

// The board's geometry, as in the Rust core. Lengths are in bricks' widths.
const WIDTH = 10;
const ROW = 0.6;
const LINE = 9.6;
const PADDLE_Y = 11.7;
/** The top's height, above the bricks. */
const TOP = 0.5;
/** The furthest from straight up that a ball can be launched, in degrees. */
const LIMIT = 70;

/** How far the arrow keys move the paddle in a second, and with Shift. */
const KEY_SPEED = 13;
const KEY_SPEED_FINE = 4;
/** The same for aiming, in degrees. */
const KEY_TURN = 80;
const KEY_TURN_FINE = 20;
/** Of the usual speed, with the option on. */
const SLOW = 0.65;
/** The most seconds a frame can count for, so a hitch slows the ball rather than losing it. */
const LONGEST_FRAME = 0.05;
/** Milliseconds for the ball to get back up to speed after a pause, so there's time to reach it. */
const EASE = 1000;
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
  ["N", "New board"],
  ["Esc", "Pause"],
];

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
        <div class="segmented" role="group" aria-label="New board by level">
          ${LEVELS.map((name, i) => `<button data-level="${i}" title="New ${name.toLowerCase()} board">${name}</button>`).join("")}
        </div>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
      </div>
      <div class="rb-play">
        <div class="rb-stage">
          <div class="rb-board" role="application" tabindex="0" aria-label="Rubble board">
            <div class="rb-field">
              <div class="rb-line" style="top:${u(LINE)}"></div>
              <div class="rb-overhead"><div class="rb-top"></div><div class="rb-bricks"></div></div>
              <div class="rb-spares" role="img"></div>
              <div class="rb-bits"></div>
              <div class="rb-aim"></div>
              <div class="rb-paddle"></div>
              <div class="rb-ball"></div>
            </div>
            <div class="rb-veil"><span>${icons.play}</span></div>
          </div>
        </div>
        <div class="rb-panel">
          ${messageHtml}
          <div class="rb-tools">
            ${tool("pause", icons.pause, "Pause", "Space")}
            ${tool("restart", icons.restart, "Start over")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, "", KEYS)}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".rubble");
  const stage = $(".rb-stage");
  const boardEl = $(".rb-board");
  const [overhead, top, wall, spares, bits, aimEl, paddleEl, ballEl] = [
    ".rb-overhead", ".rb-top", ".rb-bricks", ".rb-spares", ".rb-bits", ".rb-aim", ".rb-paddle", ".rb-ball",
  ].map((sel) => $(sel));
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [pauseBtn, restartBtn, newBtn] = ["pause", "restart", "new"].map(button);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Rubble;
  /** Only while the ball is in motion: at rest, there's nothing to pause. */
  let paused = false;
  /** Where the next ball will go, in degrees right of straight up. Null while the pointer is too low to say. */
  let aim: number | null = 0;
  let bricks: (HTMLElement | null)[] = [];

  const done = () => game.solved || game.over;
  const live = () => game.flying && !paused;

  /* ---------- Board ---------- */
  function drawBricks() {
    wall.replaceChildren();
    bricks = Array.from(game.bricks(), (hits, cell) => {
      if (!hits) return null;
      const el = document.createElement("div");
      el.style.left = u(cell % WIDTH);
      el.style.top = u(Math.floor(cell / WIDTH) * ROW);
      face(el, hits);
      wall.append(el);
      return el;
    });
  }
  function face(el: HTMLElement, hits: number) {
    el.className = `rb-brick k${hits}`;
    el.textContent = hits > 1 ? String(hits) : "";
  }

  function hit(cell: number, left: number) {
    const el = bricks[cell];
    if (!el) return;
    if (left) {
      face(el, left);
      if (!reducedMotion()) el.animate([{ transform: "translateY(-.5cqw) scale(1.05)" }, { transform: "none" }], { duration: 140, easing: "ease-out" });
      return;
    }
    const color = getComputedStyle(el).backgroundColor;
    el.remove();
    bricks[cell] = null;
    if (!reducedMotion()) crumble(cell, color);
  }

  /** What's left of a brick falls away. */
  function crumble(cell: number, color: string) {
    const x = cell % WIDTH;
    const y = (Math.floor(cell / WIDTH) + game.lowered) * ROW;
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

  function drawTop() {
    const { patience, bounces } = game;
    top.innerHTML = Array.from({ length: patience }, (_, i) => `<i${i < bounces ? ` class="on"` : ""}></i>`).join("");
    top.classList.toggle("last", patience > 0 && bounces === patience - 1);
    overhead.style.transform = `translateY(${u(game.lowered * ROW)})`;
  }

  function lower(from: number) {
    if (reducedMotion()) return;
    const at = (rows: number) => ({ transform: `translateY(${u(rows * ROW)})` });
    overhead.animate([at(from), at(game.lowered)], { duration: 200, easing: "cubic-bezier(.4, 0, .6, 1)" });
  }

  /** Only what moves, so it can run every frame. */
  function place() {
    const { paddle, ballX, ballY } = game;
    paddleEl.style.transform = `translate(${u(paddle - game.width / 2)}, ${u(PADDLE_Y)})`;
    ballEl.style.transform = `translate(${u(ballX)}, ${u(ballY)})`;
    aimEl.hidden = game.flying || done() || aim === null;
    if (!aimEl.hidden) aimEl.style.transform = `translate(${u(ballX)}, ${u(ballY)}) rotate(${aim}deg)`;
  }

  /** Everything but the bricks. */
  function paint() {
    const over = done();
    boardEl.classList.toggle("done", over);
    boardEl.classList.toggle("crushed", game.crushed);
    boardEl.classList.toggle("live", live());
    boardEl.classList.toggle("paused", paused);
    paddleEl.style.width = u(game.width);
    const spare = Math.max(0, game.balls - 1);
    spares.innerHTML = "<i></i>".repeat(spare);
    spares.setAttribute("aria-label", `${spare} spare`);
    drawTop();
    place();

    pauseBtn.disabled = !game.flying;
    const [icon, label] = paused ? [icons.play, "Resume"] : [icons.pause, "Pause"];
    if (pauseBtn.textContent !== label) {
      pauseBtn.innerHTML = `${icon}<span>${label}</span>`;
      pauseBtn.title = `${label} (Space)`;
    }
    restartBtn.disabled = !game.started;
    newBtn.classList.toggle("primary", game.solved);
    root.querySelectorAll<HTMLButtonElement>("[data-level]").forEach((b) =>
      b.setAttribute("aria-pressed", String(Number(b.dataset.level) === game.level)),
    );
    screen.classList.toggle("left", options.left);
  }

  /** What to say about the board as it now is. */
  function report() {
    if (game.solved) say("Cleared!");
    else if (game.over) say(game.crushed ? "Over the line" : "Out of balls", { label: "Try again", run: restart });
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

  /** There's no undo, so make it easy to go back after leaving a board by accident. */
  function leave(change: () => void, news: string) {
    const previous = game.started && !done() ? game.save() : null;
    change();
    announce(news);
    if (!previous) return;
    say("", {
      label: "Restore last board",
      run: () => {
        const old = Rubble.load(previous);
        if (old) open(old);
      },
    });
  }
  const newGame = (level = game.level) => leave(() => open(game.another(level, ...randomSeed())), "New board");
  const restart = () =>
    leave(() => {
      game.restart();
      show();
    }, "Started over");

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
    last = now;
    const way = Number(held.has("ArrowRight")) - Number(held.has("ArrowLeft"));
    if (way && live()) game.steer(game.paddle + way * (fine ? KEY_SPEED_FINE : KEY_SPEED) * seconds);
    else if (way && !game.flying) turn((aim ?? 0) + way * (fine ? KEY_TURN_FINE : KEY_TURN) * seconds);
    if (live()) {
      const { lowered, bounces, paddle } = game;
      const ease = Math.min(1, 0.1 + Math.max(0, now - resumedAt) / EASE);
      const hits = game.advance(seconds * ease * (options.slow ? SLOW : 1));
      for (let i = 0; i < hits.length; i += 2) hit(hits[i], hits[i + 1]);
      if (!game.flying) stopped(paddle);
      else if (game.bounces !== bounces) drawTop();
      if (game.lowered !== lowered) {
        lower(lowered);
        if (!done()) announce("The top came down");
      }
      if (now - savedAt > SAVE_EVERY) persist();
    }
    place();
    wake();
  }

  /** The ball was lost, or the board is finished. `from` is where the paddle was. */
  function stopped(from: number) {
    // Whatever was steering has to be let go and pressed again, so it doesn't aim or launch.
    press = null;
    held.clear();
    aim = 0;
    report();
    if (!done()) {
      announce(`Ball lost. ${game.balls} left`);
      if (!reducedMotion()) {
        const at = (x: number) => ({ transform: `translate(${u(x - game.width / 2)}, ${u(PADDLE_Y)})` });
        paddleEl.animate([at(from), at(game.paddle)], { duration: 200, easing: "ease-out" });
      }
      if (!reducedMotion()) ballEl.animate([{ scale: 0 }, { scale: 1 }], { duration: 220, easing: "cubic-bezier(.34, 1.56, .64, 1)" });
    }
    paint();
    persist();
  }

  const turn = (degrees: number) => (aim = Math.max(-LIMIT, Math.min(LIMIT, degrees)));
  function launch() {
    if (!game.launch(aim ?? 0)) return;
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
  // board, out of the way of the ball: the paddle moves as far as it does.
  let press: { id: number; x: number } | null = null;

  function follow(e: PointerEvent) {
    const r = boardEl.getBoundingClientRect();
    if (!game.flying) {
      const x = ((e.clientX - r.left) / r.width) * WIDTH - game.ballX;
      const y = ((e.clientY - r.top) / r.width) * WIDTH - TOP - game.ballY;
      if (y < 0) turn((Math.atan2(x, -y) * 180) / Math.PI);
      else aim = null;
    } else if (e.pointerType === "mouse") game.steer(((e.clientX - r.left) / r.width) * WIDTH);
    else if (press) game.steer(game.paddle + ((e.clientX - press.x) / r.width) * WIDTH);
    if (press) press.x = e.clientX;
    if (!frameId) place();
  }

  stage.addEventListener("pointerdown", (e) => {
    if (press || e.button !== 0 || !e.isPrimary) return;
    stage.setPointerCapture(e.pointerId);
    press = { id: e.pointerId, x: e.clientX };
    resume();
    if (!done()) follow(e);
  });
  // On the whole screen, so a mouse can overshoot the board.
  screen.addEventListener("pointermove", (e) => {
    if (press ? press.id !== e.pointerId : e.pointerType !== "mouse") return;
    if (!paused && !done() && !dialog.open) follow(e);
    else if (press) press.x = e.clientX;
  });
  stage.addEventListener("pointerup", (e) => {
    if (press?.id !== e.pointerId) return;
    press = null;
    if (aim !== null) launch();
    // A mouse goes on aiming. A finger has left.
    else if (e.pointerType !== "mouse") aim = 0;
    if (!frameId) place();
  });
  stage.addEventListener("pointercancel", (e) => {
    if (press?.id !== e.pointerId) return;
    press = null;
    aim = 0;
    if (!frameId) place();
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".rb-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
    if (target === dialog) return dialog.close(); // the backdrop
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
      case "restart": restart(); break;
      case "new": newGame(); break;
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
        else if (game.over) restart();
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
    open(saved.another(saved.level, ...randomSeed()));
    saved.free();
  } else {
    open(saved ?? new Rubble(0, ...randomSeed()));
  }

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
