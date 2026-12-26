import "./corral.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons, suits } from "../icons";
import { play } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { Corral, randomSeed } from "../wasm";

// No timer, score, or record of past boards: only the one in play is saved.

const LEVELS = ["Easy", "Medium", "Hard"];
const SAVE_KEY = "dally.corral.v1";
const OPTIONS_KEY = "dally.corral.options";
/** Which way the next wall goes: "1" for up and down. */
const UPRIGHT_KEY = "dally.corral.upright";

// The field's geometry, as in the Rust core. Lengths are in cells.
const WIDTH = 20;
const HEIGHT = 26;
const MOST_BALLS = 10;
/** Until the player picks another number, in Options. After that, each board has as many as the last. */
const FIRST_BALLS = 3;

/** Pixels a finger has to move for a press to be a swipe. */
const SWIPE = 14;
/** How far off an open cell a press can be, in cells. */
const SLACK = 1;
/** Milliseconds before an arrow key held down keeps the marker moving, and how fast. */
const HOLD = 180;
const KEY_SPEED = 22;
const KEY_SPEED_FINE = 8;
/** Of the usual speed, with the option on. Walls slow down too, so boards are as hard as they were. */
const SLOW = 0.65;
/** The most seconds a frame can count for, so a hitch slows the balls rather than losing a wall. */
const LONGEST_FRAME = 0.05;
/** Milliseconds for the balls to get back up to speed after a pause, or a freeze this long. */
const EASE = 1000;
const FREEZE = 200;
/** Milliseconds between saves while the balls are in motion. */
const SAVE_EVERY = 2000;

const WALL = 1;
const FILLED = 2;

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const OPTIONS = {
  slow: { label: "Slower balls", on: reducedMotion() },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move the marker"],
  ["Shift+arrows", "Move it slower"],
  ["S / right-click", "Switch direction"],
  ["Space", "Build, or resume"],
  ["N", "New board"],
  ["Esc", "Pause or resume"],
];

/** How many balls a board has, then what phones have in Options instead of as buttons. */
const ACTIONS = `
  <div class="co-count" role="group" aria-label="Balls">
    <span>Balls</span>
    <button class="btn" data-count="-1" aria-label="Fewer">${icons.minus}</button>
    <output></output>
    <button class="btn" data-count="1" aria-label="More">${icons.plus}</button>
  </div>
  <button class="btn phone" data-act="restart">Start over</button>
  <button class="btn phone" data-act="new">New board</button>`;

/** A length in cells, as CSS. */
const u = (n: number) => `${(n * 100) / WIDTH}cqw`;

/** The outline of every cell that's a certain kind, a row at a time. */
function outline(cells: Uint8Array, kind: (cell: number, i: number) => boolean) {
  let path = "";
  for (let row = 0; row < HEIGHT; row++) {
    for (let col = 0; col < WIDTH; col++) {
      const from = col;
      while (col < WIDTH && kind(cells[row * WIDTH + col], row * WIDTH + col)) col++;
      // A little into the next row, so no line shows between them.
      const deep = row + 1 < HEIGHT ? 1.02 : 1;
      if (col > from) path += `M${from} ${row}H${col}v${deep}H${from}z`;
    }
  }
  return path;
}

export function mountCorral(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, title: string) =>
    `<button class="btn" data-act="${act}" title="${title}">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game corral">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Corral</h1>
        <div class="segmented" role="group" aria-label="New board by level">
          ${LEVELS.map((name, i) => `<button data-level="${i}" title="New ${name.toLowerCase()} board">${name}</button>`).join("")}
        </div>
        <button class="btn ghost phone" data-act="pause"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="co-play">
        <div class="co-stage">
          <div class="co-frame">
            <div class="co-status">
              <span class="co-lives" role="img">${suits[1]}<b></b></span>
              <span class="co-meter" role="img"><span><i></i><u></u></span><b></b></span>
            </div>
            <div class="co-board" role="application" tabindex="0" aria-label="Corral field">
              <svg class="co-field" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">
                <defs><pattern id="co-hatch" width="0.9" height="0.9" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect class="ground" width="0.9" height="0.9"/><rect class="line" width="0.24" height="0.9"/></pattern></defs>
                <path class="co-filled" fill="url(#co-hatch)"/><path class="co-new"/><path class="co-walls"/>
              </svg>
              <div class="co-aim"></div>
              <div class="co-half h0" hidden><i></i></div>
              <div class="co-half h1" hidden><i></i></div>
              <div class="co-bits"></div>
              <div class="co-mark"><i>${icons.across}</i></div>
              <div class="co-balls">${`<div class="co-ball" hidden></div>`.repeat(MOST_BALLS)}</div>
              <div class="co-veil"><span>${icons.play}</span></div>
            </div>
          </div>
        </div>
        <div class="co-panel">
          ${messageHtml}
          <button class="btn" data-act="turn" title="Switch direction (S)">${icons.across}<span></span></button>
          <div class="co-tools">
            ${tool("pause", icons.pause, "Pause", "Pause (Esc)")}
            ${tool("restart", icons.restart, "Start over", "Start over")}
            ${tool("new", icons.refresh, "New", "New board (N)")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, ACTIONS, KEYS)}
    </main>`;

  const $ = <T extends Element = HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".corral");
  const boardEl = $(".co-board");
  const [aimEl, markEl, bits, lives, meter, turnBtn] = [".co-aim", ".co-mark", ".co-bits", ".co-lives", ".co-meter", "[data-act=turn]"].map((sel) => $(sel));
  const [filledPath, newPath, wallPath] = [".co-filled", ".co-new", ".co-walls"].map((sel) => $<SVGPathElement>(sel));
  const halfEls = [$(".co-half.h0"), $(".co-half.h1")];
  const ballEls = [...root.querySelectorAll<HTMLElement>(".co-ball")];
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  // Phones have their own, elsewhere on the screen.
  const [pauseBtns, restartBtns] = ["pause", "restart"].map((act) => root.querySelectorAll<HTMLButtonElement>(`[data-act="${act}"]`));

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Corral;
  let paused = false;
  /** Balls on the next board. It's the same as on this one, until it's changed in Options. */
  let count = FIRST_BALLS;
  let cells = new Uint8Array(WIDTH * HEIGHT);

  /** Where the next wall goes, and which way. A finger shows it only while it's down. */
  const marker = { x: WIDTH / 2 + 0.5, y: HEIGHT / 2 + 0.5, slack: SLACK, shown: matchMedia("(pointer: fine)").matches };
  let upright = false;
  try {
    upright = localStorage.getItem(UPRIGHT_KEY) === "1";
  } catch {
    // Blocked storage: across is as good a start as any.
  }

  const done = () => game.solved || game.over;
  const live = () => !paused && !done();

  /* ---------- Board ---------- */
  function drawField(fresh = false) {
    const before = cells;
    cells = game.cells() as Uint8Array<ArrayBuffer>;
    filledPath.setAttribute("d", outline(cells, (c) => c === FILLED));
    wallPath.setAttribute("d", outline(cells, (c) => c === WALL));
    newPath.setAttribute("d", fresh ? outline(cells, (c, i) => c === FILLED && before[i] === 0) : "");
    if (fresh && !reducedMotion()) newPath.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 450, easing: "ease-out" });

    const { percent, goal } = game;
    meter.setAttribute("aria-label", `${percent}% filled, ${goal}% needed`);
    meter.querySelector("b")!.textContent = `${percent} / ${goal}%`;
    meter.querySelector<HTMLElement>("i")!.style.transform = `scaleX(${percent / 100})`;
    meter.querySelector<HTMLElement>("u")!.style.left = `${goal}%`;
  }

  function drawLives() {
    const n = game.lives;
    lives.setAttribute("aria-label", `${n} ${n === 1 ? "life" : "lives"}`);
    lives.querySelector("b")!.textContent = String(n);
    lives.classList.toggle("last", n <= 1);
  }

  const box = (el: HTMLElement, left: number, top: number, right: number, bottom: number) =>
    (el.style.cssText = `left:${u(left)};top:${u(top)};width:${u(right - left)};height:${u(bottom - top)}`);

  /** Where a wall would go if it were built now, all the way to both ends, so a finger can't cover it. */
  function drawAim() {
    const { x, y, slack, shown } = marker;
    const show = shown && !done() && !paused && !press?.off;
    const at = show ? game.aim(x, y, upright, slack) : [];
    const [line, split, from, to] = at;
    aimEl.hidden = !at.length;
    markEl.hidden = !show;
    if (!show) return;
    markEl.classList.toggle("none", !at.length);
    markEl.classList.toggle("upright", upright);
    let [mx, my] = [x, y];
    if (at.length) {
      [mx, my] = upright ? [line + 0.5, split] : [split, line + 0.5];
      if (upright) box(aimEl, line, from, line + 1, to);
      else box(aimEl, from, line, to, line + 1);
    }
    markEl.style.transform = `translate(${u(mx)}, ${u(my)})`;
  }

  /** Only what moves by itself, so it can run every frame. */
  function place() {
    const balls = game.balls();
    ballEls.forEach((el, i) => {
      el.hidden = 2 * i >= balls.length;
      if (!el.hidden) el.style.transform = `translate(${u(balls[2 * i])}, ${u(balls[2 * i + 1])})`;
    });
    const growing = game.growing();
    halfEls.forEach((el, half) => {
      const [ended, left, top, right, bottom] = growing.subarray(5 * half, 5 * half + 5);
      el.hidden = !(right > left && bottom > top);
      if (el.hidden) return;
      box(el, left, top, right, bottom);
      el.classList.toggle("up", right - left === 1);
      el.classList.toggle("ended", ended === 1);
    });
    boardEl.classList.toggle("building", growing.length > 0);
  }

  function drawTurn() {
    const name = upright ? "Up and down" : "Across";
    turnBtn.classList.toggle("upright", upright);
    turnBtn.querySelector("span")!.textContent = name;
    turnBtn.setAttribute("aria-label", `Next wall: ${name.toLowerCase()}`);
  }

  /** Everything but the field. */
  function paint() {
    boardEl.classList.toggle("done", done());
    boardEl.classList.toggle("solved", game.solved);
    boardEl.classList.toggle("live", live());
    boardEl.classList.toggle("paused", paused);
    drawLives();
    drawTurn();
    drawAim();
    place();

    const [icon, label] = paused ? [icons.play, "Resume"] : [icons.pause, "Pause"];
    pauseBtns.forEach((b) => {
      b.disabled = done();
      if (b.getAttribute("aria-label") === label) return;
      b.innerHTML = b.classList.contains("phone") ? icon : `${icon}<span>${label}</span>`;
      b.title = `${label} (Esc)`;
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
    if (game.solved) say("Corralled!", { label: "New board", run: () => newGame() });
    else if (game.over) say("Out of lives", { label: "Try again", run: restart });
    else say("");
  }

  /* ---------- Saving ---------- */
  let savedAt = 0;
  function persist() {
    savedAt = performance.now();
    store(SAVE_KEY, toB64(game.save()));
  }

  /** Show the board as it now is. */
  function show(wait: boolean) {
    paused = wait && !done();
    last = 0;
    resumedAt = performance.now();
    press = null;
    bits.replaceChildren();
    report();
    drawField();
    paint();
    persist();
    wake();
  }
  function open(next: Corral, wait = false) {
    game?.free();
    game = next;
    count = game.count;
    show(wait);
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
        const old = Corral.load(previous);
        if (old) open(old, true);
      },
    });
  }
  const newGame = (level = game.level, wait = false) =>
    leave(() => open(new Corral(level, count, ...randomSeed()), wait), `New board, ${count} ${count === 1 ? "ball" : "balls"}`);
  const restart = () =>
    leave(() => {
      game.restart();
      show(false);
    }, "Started over");

  /* ---------- Time ---------- */
  let frameId = 0;
  let last = 0;
  let resumedAt = -Infinity;

  function wake() {
    if (!frameId && live()) frameId = requestAnimationFrame(frame);
  }

  function frame(now: number) {
    frameId = 0;
    if (!live()) return;
    const seconds = last ? Math.min((now - last) / 1000, LONGEST_FRAME) : 0;
    if (last && now - last > FREEZE) resumedAt = now;
    last = now;
    moveByKey(now, seconds);

    const ease = Math.min(1, 0.1 + Math.max(0, now - resumedAt) / EASE);
    const events = game.advance(seconds * ease * (options.slow ? SLOW : 1));
    if (events.length) happened(events);
    place();
    if (now - savedAt > SAVE_EVERY) persist();
    wake();
  }

  function happened(events: Uint8Array) {
    // 0 is the wall breaking, 1 is it finished, and 2 an area filling in.
    const broke = events.includes(0);
    if (broke) play(game.over ? "lost" : "smash");
    if (events.includes(1)) play(game.solved ? "win" : events.includes(2) ? "sweep" : "place");
    if (broke) {
      halfEls.forEach((el) => el.hidden || crumble(el));
      drawLives();
      if (!reducedMotion()) lives.animate([{ transform: "scale(1.5)" }, { transform: "none" }], { duration: 350, easing: "ease-out" });
    }
    if (events.includes(1)) {
      if (game.solved && lastBuilt) lightFrom(lastBuilt.x, lastBuilt.y);
      drawField(true);
      drawAim();
    }
    if (done()) {
      press = null;
      held.clear();
      report();
      paint();
      persist();
    } else if (broke) announce(`Wall lost. ${lives.getAttribute("aria-label")} left`);
    else if (events.includes(2)) announce(`${game.percent}% filled`);
  }

  /** A wall that was hit turns red and falls away. It's still where the last frame drew it. */
  function crumble(half: HTMLElement) {
    const gone = half.cloneNode() as HTMLElement;
    gone.hidden = false;
    gone.classList.add("broken");
    bits.append(gone);
    const to = reducedMotion() ? { opacity: 0 } : { opacity: 0, transform: `translateY(${u(1)})` };
    gone.animate([{ opacity: 1 }, { opacity: 1, offset: 0.3 }, to], { duration: 420, easing: "ease-in" }).onfinish = () => gone.remove();
  }

  /** A win lights up the board from the last wall, all the way to the farthest corner. */
  let lastBuilt: { x: number; y: number } | null = null;
  function lightFrom(x: number, y: number) {
    const reach = Math.hypot(Math.max(x, WIDTH - x), Math.max(y, HEIGHT - y));
    for (const [name, share] of [["x", x / WIDTH], ["y", y / HEIGHT], ["reach", reach / WIDTH]] as const) {
      boardEl.style.setProperty(`--${name}`, `${(100 * share).toFixed(1)}%`);
    }
  }

  function pause() {
    if (!live()) return;
    paused = true;
    press = null;
    held.clear();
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

  /* ---------- Building ---------- */
  function face(up: boolean) {
    if (up === upright) return;
    upright = up;
    store(UPRIGHT_KEY, up ? "1" : "0");
    drawTurn();
    drawAim();
  }
  function build() {
    if (!live()) return;
    const { x, y, slack } = marker;
    if (game.build(x, y, upright, slack)) {
      lastBuilt = { x, y };
      play("tap");
      report();
      restartBtns.forEach((b) => (b.disabled = false));
      place();
    } else if (!reducedMotion()) {
      // One is still growing, a ball is right there, or it isn't open.
      const nudge = (by: number) => ({ transform: `translateX(${u(by)})` });
      markEl.firstElementChild!.animate([nudge(0), nudge(-0.4), nudge(0.4), nudge(0)], { duration: 180 });
    }
  }

  /* ---------- Pointer ---------- */
  // A mouse builds with a click, and switches with the other button. A finger builds when it
  // lets go, so a quick tap does it, and holding it down shows where the wall would go. Swiping
  // sets the direction, and coming back to where it started calls it off.
  let press: { id: number; x: number; y: number; was: boolean; swiped: boolean; off: boolean } | null = null;

  function point(e: PointerEvent) {
    const r = boardEl.getBoundingClientRect();
    const [x, y] = [((e.clientX - r.left) / r.width) * WIDTH, ((e.clientY - r.top) / r.width) * WIDTH];
    mark(x, y, SLACK);
  }
  function mark(x: number, y: number, slack: number) {
    const within = (n: number, most: number) => Math.max(0.01, Math.min(most - 0.01, n));
    Object.assign(marker, { x: within(x, WIDTH), y: within(y, HEIGHT), slack, shown: true });
    drawAim();
  }

  boardEl.addEventListener("pointerdown", (e) => {
    if (press || done()) return;
    const mouse = e.pointerType === "mouse";
    if (mouse && e.button === 2 && live()) return face(!upright);
    if (e.button !== 0 || !e.isPrimary) return;
    // This press only resumes, so it can't waste a wall.
    if (paused) return resume();
    if (!mouse) {
      boardEl.setPointerCapture(e.pointerId);
      press = { id: e.pointerId, x: e.clientX, y: e.clientY, was: upright, swiped: false, off: false };
    }
    point(e);
    if (mouse) build();
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (!press) {
      if (e.pointerType === "mouse" && live()) point(e);
      return;
    }
    if (press.id !== e.pointerId) return;
    const [dx, dy] = [e.clientX - press.x, e.clientY - press.y];
    if (Math.hypot(dx, dy) >= SWIPE) {
      press.swiped = true;
      press.off = false;
      face(Math.abs(dy) > Math.abs(dx));
    } else if (press.swiped) {
      press.off = true;
      face(press.was);
    }
    drawAim();
  });
  function lift(e: PointerEvent, builds: boolean) {
    if (press?.id !== e.pointerId) return;
    const { off } = press;
    press = null;
    if (builds && !off) build();
    marker.shown = false;
    drawAim();
  }
  boardEl.addEventListener("pointerup", (e) => lift(e, true));
  boardEl.addEventListener("pointercancel", (e) => lift(e, false));
  boardEl.addEventListener("contextmenu", (e) => e.preventDefault());
  boardEl.addEventListener("pointerleave", (e) => {
    if (e.pointerType !== "mouse" || press) return;
    marker.shown = false;
    drawAim();
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".co-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
    if (target === dialog) return dialog.close(); // the backdrop
    if (target.closest("[data-appearance]")) return pause();
    const t = target.closest<HTMLElement>("[data-act], [data-level], [data-count]");
    if (!t) return;
    if (t.dataset.count) {
      count += Number(t.dataset.count);
      return drawCount();
    }
    if (t.dataset.level) return newGame(Number(t.dataset.level));
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options":
        pause();
        drawCount();
        dialog.showModal();
        break;
      case "close": dialog.close(); break;
      case "pause": paused ? resume() : pause(); break;
      case "turn": face(!upright); break;
      case "restart":
        dialog.close();
        // With another number of balls, it can't be the same board.
        count === game.count ? restart() : newGame();
        break;
      case "new":
        dialog.close();
        newGame();
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, paint);
  function drawCount() {
    dialog.querySelector("output")!.textContent = String(count);
    const [fewer, more] = dialog.querySelectorAll<HTMLButtonElement>("[data-count]");
    fewer.disabled = count <= 1;
    more.disabled = count >= MOST_BALLS;
  }
  // However it's closed. The new board waits, like any other after Options. This comes a moment
  // after closing, when the player may have left.
  dialog.addEventListener("close", () => {
    if (dialog.isConnected && count !== game.count) newGame(game.level, true);
  });

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  /** The arrow keys that are down, and since when. */
  const held = new Map<string, number>();
  let fine = false;

  function moveByKey(now: number, seconds: number) {
    let [dx, dy] = [0, 0];
    held.forEach((since, key) => {
      if (now - since < HOLD) return;
      dx += ARROWS[key][0];
      dy += ARROWS[key][1];
    });
    const far = (fine ? KEY_SPEED_FINE : KEY_SPEED) * seconds;
    if (dx || dy) mark(marker.x + dx * far, marker.y + dy * far, 0);
  }

  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey || e.metaKey || e.ctrlKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if ((k === " " || k === "Enter") && (e.target as Element).closest?.("button")) return;
    fine = e.shiftKey;
    const arrow = ARROWS[k];
    if (arrow) {
      e.preventDefault();
      if (e.repeat || !live()) return;
      // One cell at a time, from the middle of one to the next.
      held.set(k, performance.now());
      mark(Math.floor(marker.x) + 0.5 + arrow[0], Math.floor(marker.y) + 0.5 + arrow[1], 0);
      return;
    }
    if (e.repeat) return;
    switch (k) {
      case " ":
      case "Enter":
        if (paused) resume();
        else if (game.solved) newGame();
        else if (game.over) restart();
        else build();
        break;
      case "s":
        face(!upright);
        announce(upright ? "Up and down" : "Across");
        break;
      case "n": newGame(); break;
      case "Escape": paused ? resume() : pause(); break;
      default: return;
    }
    e.preventDefault();
  }
  function onKeyUp(e: KeyboardEvent) {
    fine = e.shiftKey;
    held.delete(e.key);
  }
  document.addEventListener("keydown", onKey);
  document.addEventListener("keyup", onKeyUp);

  /* ---------- Looking away ---------- */
  const onHidden = () => document.hidden && pause();
  window.addEventListener("blur", pause);
  window.addEventListener("pagehide", pause);
  document.addEventListener("visibilitychange", onHidden);

  /* ---------- Start ---------- */
  function restore(): Corral | undefined {
    try {
      return Corral.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }
  const saved = restore();
  if (saved?.solved) {
    open(new Corral(saved.level, saved.count, ...randomSeed()), true);
    saved.free();
  } else {
    open(saved ?? new Corral(0, FIRST_BALLS, ...randomSeed()), true);
  }

  return () => {
    persist();
    cancelAnimationFrame(frameId);
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", pause);
    window.removeEventListener("pagehide", pause);
    document.removeEventListener("visibilitychange", onHidden);
    game.free();
  };
}
