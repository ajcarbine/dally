import "./windfall.css";
import { bubble, colorName } from "../bubble-sets";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Windfall, type WindfallShot } from "../wasm";

// No timer, score, or record of past boards: only the one in play is saved.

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
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["← / →", "Aim"],
  ["Shift+← / →", "Aim finely"],
  ["Space", "Shoot"],
  ["S", "Swap"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New board"],
  ["Esc", "Dismiss"],
];

const center = (cell: number) => {
  const row = Math.floor(cell / WIDTH);
  return { x: (cell % WIDTH) + 0.5 + (row % 2) / 2, y: row * ROW_HEIGHT + 0.5 };
};

/** Copy a shot out of the Rust core's memory. */
function read(shot: WindfallShot) {
  const { path, cell, clears, popped, dropped, lowered } = shot;
  shot.free();
  const points = Array.from({ length: path.length / 2 }, (_, i) => ({ x: path[2 * i], y: path[2 * i + 1] }));
  return { points, cell, clears, popped: [...popped], dropped: [...dropped], lowered };
}

interface Hint {
  degrees: number;
  swap: boolean;
}

export function mountWindfall(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game windfall">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Windfall</h1>
        <div class="segmented" role="group" aria-label="New board by level">
          ${LEVELS.map((name, i) => `<button data-level="${i}" title="New ${name.toLowerCase()} board">${name}</button>`).join("")}
        </div>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
      </div>
      <div class="wf-play">
        <div class="wf-stage">
          <svg class="wf-board" viewBox="0 ${-CEILING} ${WIDTH} ${HEIGHT + CEILING}" role="application" tabindex="0" aria-label="Windfall board">
            <path class="wf-floor" d="M0 ${FLOOR}H${WIDTH}"/>
            <g class="wf-overhead">
              <g class="wf-ceiling"></g>
              <g class="wf-hung"></g>
            </g>
            <g class="wf-aim hinted"></g>
            <g class="wf-aim live"></g>
            <g class="wf-tray"></g>
            <g class="wf-moving"></g>
          </svg>
        </div>
        <div class="wf-panel">
          ${messageHtml}
          <div class="wf-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("swap", icons.swap, "Swap", "S")}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(OPTIONS, `<button class="btn" data-act="restart">Start over</button>`, KEYS)}
    </main>`;

  const $ = <T extends Element>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $<HTMLElement>(".windfall");
  const stage = $<HTMLElement>(".wf-stage");
  const boardEl = $<SVGSVGElement>(".wf-board");
  const [overhead, ceiling, hung, hintLine, aimLine, tray, moving] = [
    ".wf-overhead", ".wf-ceiling", ".wf-hung", ".wf-aim.hinted", ".wf-aim.live", ".wf-tray", ".wf-moving",
  ].map((sel) => $<SVGGElement>(sel));
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, swapBtn, hintBtn, newBtn] = ["undo", "redo", "swap", "hint", "new"].map(button);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Windfall;
  /** Where the aim line points, while there is one. */
  let aim: number | null = null;
  let hint: Hint | null = null;
  /** Skips to the end of the shot that's still moving. */
  let settle: (() => void) | null = null;

  /* ---------- Board ---------- */
  /** How far down everything hanging from the ceiling is. */
  const drop = () => game.lowered * ROW_HEIGHT;

  /** The ceiling, with a mark for each miss until it lowers again. */
  function drawCeiling(lowered: number, misses: number) {
    const { patience } = game;
    const marks = Array.from({ length: patience }, (_, i) => {
      const x = WIDTH / 2 + (i - (patience - 1) / 2) * 0.6;
      return `<circle${i < misses ? ` class="on"` : ""} cx="${x}" cy="${-CEILING / 2}" r=".12"/>`;
    });
    const height = lowered * ROW_HEIGHT;
    overhead.setAttribute("transform", `translate(0 ${height})`);
    ceiling.innerHTML = `<rect y="${-CEILING - height}" width="${WIDTH}" height="${CEILING + height}"/>${marks.join("")}`;
    ceiling.classList.toggle("last", patience > 0 && misses === patience - 1);
  }

  /** Move the ceiling from where it was, or shake it when one more miss would lower it. */
  function moveCeiling(from: number, shake = false) {
    overhead.getAnimations().forEach((a) => a.cancel());
    if ((from === game.lowered && !shake) || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const at = (x: number, y: number) => ({ transform: `translate(${x}px, ${y}px)` });
    if (from !== game.lowered) overhead.animate([at(0, from * ROW_HEIGHT), at(0, drop())], { duration: 260, easing: "cubic-bezier(.4, 0, .6, 1)" });
    else overhead.animate([0, -0.07, 0.07, -0.05, 0.05, 0].map((x) => at(x, drop())), { duration: 280 });
  }

  function drawHung(cells: Uint8Array) {
    hung.innerHTML = Array.from(cells, (k, i) => {
      const { x, y } = center(i);
      return bubble(k, x, y);
    }).join("");
  }

  function drawLine(line: SVGGElement, degrees: number | null, color: number, ghost: boolean) {
    line.replaceChildren();
    if (degrees === null || !color) return;
    const { points, cell } = read(game.aim(degrees));
    const end = points[points.length - 1];
    let html = `<polyline points="${points.map(({ x, y }) => `${x},${y}`).join(" ")}"/>`;
    if (cell >= 0 && ghost) {
      const x = center(cell).x;
      const y = center(cell).y + drop();
      html += `${bubble(color, x, y)}<circle class="ring" cx="${x}" cy="${y}" r=".47"/>`;
    } else if (cell < 0) {
      html += `<path class="cross" d="M${end.x - 0.25} ${end.y - 0.25}l.5.5m0-.5l-.5.5"/>`;
    }
    line.innerHTML = html;
    line.classList.toggle("none", cell < 0);
  }

  /** Only what aiming changes, so it keeps up with a finger. */
  function paintAim() {
    drawLine(aimLine, settle || boardEl.classList.contains("full") ? null : aim, game.hand()[0], game.level === GHOST_LEVEL);
  }

  function paint() {
    // With no room left there's nothing to shoot, once the last shot has landed.
    const full = !settle && game.stuck;
    const [now, next] = full ? [0, 0] : game.hand();
    boardEl.classList.toggle("full", full);
    drawCeiling(game.lowered, game.misses);
    drawHung(game.board());
    tray.innerHTML = `<rect y="${FLOOR}" width="${WIDTH}" height="${HEIGHT - FLOOR}"/>
      ${bubble(next, NEXT.x, NEXT.y, 0.72)}
      ${now ? `<path class="arrows" d="M3.74 12.12h.6m-.45-.15l-.15.15.15.15m.3-.3l.15.15-.15.15"/>` : ""}
      ${hint?.swap ? `<circle class="ring" cx="${NEXT.x}" cy="${NEXT.y}" r=".45"/>` : ""}
      ${bubble(now, SHOOTER.x, SHOOTER.y)}`;
    drawLine(hintLine, hint?.degrees ?? null, hint?.swap ? next : now, true);
    paintAim();

    const solved = game.solved;
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    swapBtn.disabled = now === next;
    hintBtn.disabled = solved || full;
    newBtn.classList.toggle("primary", solved);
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
      say("Solved!");
    } else if (game.stuck) {
      say("No room left", { label: "Undo", run: undo });
    }
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function open(next: Windfall) {
    settle?.();
    overhead.getAnimations().forEach((a) => a.cancel());
    game?.free();
    game = next;
    aim = null;
    drag = null;
    quiet();
    report();
    paint();
    persist();
  }

  function newGame(level = game.level) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game.canUndo && !game.solved ? game.save() : null;
    open(new Windfall(level, ...randomSeed()));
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
  function shoot(degrees: number) {
    settle?.();
    if (game.solved) return;
    const color = game.hand()[0];
    const before = game.board();
    const { lowered, misses } = game;
    const down = drop();
    const result = game.shoot(degrees);
    if (!result) return announce("No room there");
    const shot = read(result);
    moveCeiling(game.lowered);
    persist();
    quiet();
    const [now] = game.hand();
    const x = center(shot.cell).x;
    const y = center(shot.cell).y + down;
    const last = !shot.clears && game.patience > 0 && game.misses === game.patience - 1;
    const landed = shot.clears ? `Cleared ${shot.clears}` : `Row ${Math.floor(shot.cell / WIDTH) + 1}, column ${(shot.cell % WIDTH) + 1}`;
    const above = shot.lowered ? ". The ceiling came down" : last ? ". One more miss lowers the ceiling" : "";
    announce(`${landed}${above}${now ? `. Next, ${colorName(now)}` : ""}`);

    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      report();
      return paint();
    }

    let running: Animation[] = [];
    settle = () => {
      settle = null;
      running.forEach((a) => a.cancel());
      moving.replaceChildren();
      report();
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
    drawCeiling(lowered, misses);
    drawHung(before);
    moving.innerHTML = `<g>${bubble(color, 0, 0)}</g>`;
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
      if (!shot.clears) {
        settle?.();
        return moveCeiling(lowered, last);
      }
      // Then the group pops outward from it, and what hung from them falls.
      drawHung(game.board());
      const piece = (i: number) => {
        const at = center(i);
        return bubble(i === shot.cell ? color : before[i], at.x, at.y + down);
      };
      moving.innerHTML = [...shot.popped, ...shot.dropped].map(piece).join("");
      const pieces = [...moving.querySelectorAll(".bubble")];
      const pops = shot.popped.map((_, i) =>
        pieces[i].animate([{ transform: "scale(1)" }, { transform: "scale(1.2)", offset: 0.35 }, { transform: "scale(0)" }], {
          duration: 190,
          delay: Math.min(i * 22, 260),
          easing: "ease-in",
          fill: "both",
        }),
      );
      const falls = shot.dropped.map((_, i) =>
        pieces[shot.popped.length + i].animate(
          [{ transform: "none", opacity: 1 }, { opacity: 1, offset: 0.5 }, { transform: "translateY(7px)", opacity: 0 }],
          { duration: 460, delay: 120 + (i % 5) * 18, easing: "cubic-bezier(.5, 0, .9, .6)", fill: "both" },
        ),
      );
      then([...pops, ...falls], () => settle?.());
    });
  }

  function swap() {
    settle?.();
    if (game.stuck || !game.swap()) return;
    quiet();
    report();
    announce(`Next, ${colorName(game.hand()[0])}`);
    paint();
    persist();
  }

  function step(move: () => boolean) {
    settle?.();
    const from = game.lowered;
    if (!move()) return;
    quiet();
    report();
    paint();
    moveCeiling(from);
    persist();
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  /* ---------- Hint ---------- */
  function nextHint() {
    settle?.();
    if (hint) {
      const { degrees, swap } = hint;
      if (swap) game.swap();
      return shoot(degrees);
    }
    const found = game.hint();
    if (!found) return;
    const [degrees, swap, clears, group] = found;
    hint = { degrees, swap: swap > 0 };
    aim = null; // one line at a time
    const what = clears ? `Clears ${clears}` : group > 1 ? "Makes a pair" : "Out of the way";
    say(hint.swap ? `${what}, after a swap` : what, { label: "Shoot", run: nextHint }, {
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
  let drag: { id: number; swap: boolean } | null = null;

  /** The angle from the shooter to the pointer, or null below the line. */
  function angleAt(e: PointerEvent): number | null {
    const r = boardEl.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * WIDTH;
    const y = ((e.clientY - r.top) / r.height) * (HEIGHT + CEILING) - CEILING;
    if (y > FLOOR) return null;
    const degrees = (Math.atan2(x - SHOOTER.x, SHOOTER.y - y) * 180) / Math.PI;
    return Math.max(-LIMIT, Math.min(LIMIT, degrees));
  }
  function point(e: PointerEvent) {
    aim = game.solved ? null : angleAt(e);
    paintAim();
  }

  stage.addEventListener("pointerdown", (e) => {
    if (drag || e.button !== 0 || !e.isPrimary) return;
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
    if (at !== null) shoot(at);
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

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".wf-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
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
      case "swap": swap(); break;
      case "hint": nextHint(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        step(() => game.restart());
        break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, paint);

  /* ---------- Keyboard ---------- */
  function turn(by: number) {
    if (game.solved) return;
    // The first press only shows where it points.
    aim = aim === null ? 0 : Math.max(-LIMIT, Math.min(LIMIT, aim + by));
    paintAim();
    const { cell, clears } = read(game.aim(aim));
    announce(cell < 0 ? "No room" : `Row ${Math.floor(cell / WIDTH) + 1}, column ${(cell % WIDTH) + 1}${clears ? `, clears ${clears}` : ""}`);
  }

  function onKey(e: KeyboardEvent) {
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
        if (aim === null) turn(0);
        else shoot(aim);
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
      default: return;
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
  open(saved && !saved.solved ? saved : new Windfall(saved?.level ?? 0, ...randomSeed()));

  return () => {
    settle?.();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
