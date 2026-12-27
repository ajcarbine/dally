import "./signpost.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { moveSounds, play, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Signpost } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

const SIZES = [4, 5, 6, 7];
const SAVE_KEY = "dally.signpost.v1";
const OPTIONS_KEY = "dally.signpost.options";
const NONE = 255;
const LONG_PRESS_MS = 340;
/** Length of the drag arrow's head, in squares. */
const HEAD = 0.24;
/** How long the winning pulse takes: a little to start with, and more for each square. */
const PULSE_MS = 700, PULSE_STEP_MS = 40;
/** Units to a square where it's drawn. With only one, browsers measure curves too roughly, and
    leave gaps between the links. */
const UNIT = 100;
/** How far its curves swing: a share of each link, up to a limit. */
const SWING = 0.4, MAX_SWING = 0.8 * UNIT;
/** How near the edge a curve can aim. It never gets quite that far, so its glow stays on the board. */
const EDGE = 0.08 * UNIT;

const OPTIONS = {
  clashes: { label: "Mark conflicting numbers", on: true },
  corners: { label: "Corner to corner (next puzzle)", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Space", "Select or link"],
  ["Shift+Space", "Link backward"],
  ["Backspace", "Unlink"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
  ["Esc", "Deselect"],
];

// Codes from the Rust core.
const CONSECUTIVE = 0, ONE_WAY_OUT = 1;
const NO_ROOM = 2;

const DIRECTIONS = ["up", "up and right", "right", "down and right", "down", "down and left", "left", "up and left"];

/** Bold until it's used, then dim and smaller. A diagonal one is nudged along, so that what
    shows of it is centered: its tail reaches further from the pivot than its tip. */
export const arrow = (dir: number, used: boolean) =>
  `<svg class="arrow${used ? " used" : ""}" viewBox="0 0 24 24" aria-hidden="true"><path transform="rotate(${dir * 45} 12 12) translate(0 ${dir % 2 ? -1.65 : 0})" d="M12 2.5l8 9h-4.7v10H8.7v-10H4z"/></svg>`;
export const star = `<svg class="star" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.2l3 6.4 7 .9-5.1 4.8 1.3 6.9-6.2-3.4-6.2 3.4 1.3-6.9L2 9.5l7-.9z"/></svg>`;

interface Hint {
  from: number;
  to: number;
  reason: number;
  /** Squares only counting rules out. */
  crowded: number[];
  /** First press says where to look; the second explains. */
  explained: boolean;
}

/** Which square to think about, and which way. The board shows where. */
function nudge(h: Hint): string {
  if (h.reason === CONSECUTIVE) return "Next number in reach";
  return (h.reason === ONE_WAY_OUT ? "One way out" : "One way in") + (h.crowded.length ? ", by counting" : "");
}

function explain(h: Hint): string {
  if (h.reason === CONSECUTIVE) return "Consecutive numbers";
  if (h.crowded.length) return "Too few numbers for the crossed squares";
  return h.reason === ONE_WAY_OUT ? "Only free square in reach" : "Only free arrow in reach";
}

export function mountSignpost(root: HTMLElement): () => void {
  const tool = (act: string, icon: string, label: string, key: string) =>
    `<button class="btn" data-act="${act}" title="${label} (${key})">${icon}<span>${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game signpost">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Signpost</h1>
        <div class="segmented" role="group" aria-label="New puzzle by size">
          ${SIZES.map((s) => `<button data-size="${s}" title="New ${s} by ${s} puzzle">${s}×${s}</button>`).join("")}
        </div>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="sp-play">
        <div class="sp-stage">
          <div class="sp-board" role="grid" tabindex="0" aria-label="Signpost board"></div>
        </div>
        <div class="sp-panel">
          ${messageHtml}
          <div class="sp-tools">
            ${tool("undo", icons.undo, "Undo", "U")}
            ${tool("redo", icons.redo, "Redo", "R")}
            ${tool("cut", icons.unlink, "Unlink", "Backspace")}
            ${tool("hint", icons.hint, "Hint", "H")}
            ${tool("check", icons.check, "Check", "C")}
            ${tool("new", icons.refresh, "New", "N")}
          </div>
        </div>
      </div>
      <div class="sp-preview" aria-hidden="true" hidden></div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(
        OPTIONS,
        `<button class="btn" data-act="restart">Start over</button>
         <ul class="sp-legend">
           <li>${arrow(2, false)} Free arrow</li>
           <li>${arrow(2, true)} Used arrow</li>
           <li><i class="dot"></i> No way in yet</li>
           <li>${star} End</li>
           <li><i class="dot in"></i> Backward (right-click or hold)</li>
         </ul>`,
        KEYS,
      )}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".signpost");
  const boardEl = $(".sp-board");
  const preview = $(".sp-preview");
  const say = messageStrip(root);
  /** For screen readers: what the board otherwise only shows. */
  const announce = (text: string) => ($(".announce").textContent = text);
  const dialog = $<HTMLDialogElement>(".options");
  $(".message").insertAdjacentHTML(
    "beforeend",
    `<button class="btn sp-turn" data-act="turn" title="Backward (Shift+Space)" hidden>${icons.swap}Backward</button>`,
  );
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, cutBtn, hintBtn, checkBtn, newBtn, turnBtn] = ["undo", "redo", "cut", "hint", "check", "new", "turn"].map(button);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Signpost;
  let size = 0;
  let dirs: Uint8Array = new Uint8Array();
  let givens: Uint8Array = new Uint8Array();
  let selected = -1;
  let back = false; // linking backward: the next square picked leads to the selected one
  let targets: number[] = []; // squares that can be picked next
  let cursor = 0; // where the arrow keys are
  let keys = false; // show the cursor only while the keyboard is in use
  let hint: Hint | null = null;
  let wrong = new Set<number>(); // shown by Check

  /* ---------- Board ---------- */
  let cells: HTMLElement[] = [];
  let line!: SVGLineElement;

  function build() {
    cells = Array.from({ length: size * size }, (_, i) => {
      const c = document.createElement("div");
      c.id = `sp${i}`;
      c.setAttribute("role", "gridcell");
      return c;
    });
    boardEl.style.setProperty("--n", String(size));
    boardEl.innerHTML = `<svg class="sp-line" viewBox="0 0 ${size} ${size}" aria-hidden="true"><defs><marker id="sp-head" viewBox="0 0 10 10" refY="5" markerUnits="userSpaceOnUse" markerWidth="${HEAD}" markerHeight="${HEAD}" orient="auto"><path d="M0 0l10 5-10 5z"/></marker></defs><line marker-end="url(#sp-head)" /></svg><svg class="sp-pulse" viewBox="0 0 ${size * UNIT} ${size * UNIT}" aria-hidden="true"></svg>`;
    line = boardEl.querySelector("line")!;
    boardEl.append(
      ...Array.from({ length: size }, (_, r) => {
        const row = document.createElement("div");
        row.setAttribute("role", "row");
        row.append(...cells.slice(r * size, (r + 1) * size));
        return row;
      }),
    );
  }

  /** What a square says: its number, or its chain's letter and how far along it is. */
  const label = (number: number, letter: number, place: number) =>
    number ? String(number) : letter ? String.fromCharCode(96 + letter) + (place ? `+${place}` : "") : "";

  function labels(): string[] {
    const numbers = game.numbers(), letters = game.letters(), places = game.places();
    return Array.from(numbers, (n, i) => label(n, letters[i], places[i]));
  }

  function paint() {
    const text = labels();
    const numbers = game.numbers(), letters = game.letters(), next = game.next(), prev = game.prev();
    const solved = game.solved;
    const clashes = new Set(options.clashes ? game.clashes() : []);
    const explained = hint?.explained ? hint : null;
    const before = selected >= 0 ? [...game.sources(selected)] : [];
    targets = selected < 0 ? [] : back ? before : [...game.targets(selected)];
    // A nudge shows only the square to think about.
    const key = !hint ? [] : explained ? [hint.from, hint.to] : [hint.reason === CONSECUTIVE || hint.reason === ONE_WAY_OUT ? hint.from : hint.to];
    // With something to pick, everything that isn't part of the choice steps back.
    const bright = new Set([selected, ...targets, ...clashes, ...wrong, ...key, ...(explained?.crowded ?? [])]);
    const last = size * size;
    // Nothing on a solved board changes, and new marks would play their part of the pulse again.
    const settled = solved && boardEl.classList.contains("solved");

    cells.forEach((c, i) => {
      const used = next[i] !== NONE;
      const end = givens[i] === last;
      const loose = prev[i] === NONE && givens[i] !== 1;

      let cls = "sp";
      if (givens[i]) cls += " given";
      if (numbers[i]) cls += " number";
      if (letters[i]) cls += ` chain c${letters[i] - 1}`;
      if ((used || end) && !loose) cls += " done";
      if (i === selected) cls += back ? " sel back" : " sel";
      if (targets.includes(i)) cls += " to";
      if (keys && i === cursor) cls += " cursor";
      if (clashes.has(i)) cls += " clash";
      if (wrong.has(i)) cls += " wrong";
      if (key.includes(i)) cls += " key";
      if (explained?.crowded.includes(i)) cls += " out";
      if (targets.length && !bright.has(i)) cls += " dim";
      c.className = cls;
      if (!settled) c.innerHTML = `<b>${text[i]}</b>${end ? star : arrow(dirs[i], used)}${loose ? `<i class="dot"></i>` : ""}`;

      const says = [
        `Row ${Math.floor(i / size) + 1}, column ${(i % size) + 1}`,
        text[i] ? (letters[i] ? `chain ${text[i].replace("+", " plus ")}` : text[i]) : "no number",
        end ? "the last square" : `points ${DIRECTIONS[dirs[i]]}, ${used ? "used" : "not used"}`,
      ];
      if (loose) says.push("nothing leads here yet");
      if (targets.includes(i)) says.push(back ? "could lead to the selected square" : "can come next");
      if (i === selected && back) says.push("linking backward");
      if (clashes.has(i)) says.push("conflict");
      if (wrong.has(i)) says.push("linked to the wrong square");
      c.setAttribute("aria-label", says.join(", "));
      c.setAttribute("aria-selected", String(i === selected));
    });

    boardEl.classList.toggle("solved", solved);
    boardEl.setAttribute("aria-activedescendant", `sp${cursor}`);
    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    cutBtn.disabled = selected < 0 || !game.canCut(selected);
    hintBtn.disabled = checkBtn.disabled = solved;
    turnBtn.hidden = selected < 0;
    turnBtn.disabled = !back && !before.length;
    turnBtn.classList.toggle("on", back);
    turnBtn.setAttribute("aria-pressed", String(back));
    newBtn.classList.toggle("primary", solved);
    root.querySelectorAll<HTMLButtonElement>("[data-size]").forEach((b) =>
      b.setAttribute("aria-pressed", String(Number(b.dataset.size) === size)),
    );
    screen.classList.toggle("left", options.left);
  }

  function flash(list: Iterable<number>, name: "flash" | "deny") {
    if (game.solved) return; // the pulse is enough, and this would cancel its light
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    for (const i of list) {
      cells[i].getAnimations().forEach((a) => a.cancel());
      if (name === "flash") {
        cells[i].animate([{ backgroundColor: "var(--sp-flash)" }, {}], { duration: 500, easing: "ease-out" });
      } else {
        const ring: Keyframe = { outline: "4px solid var(--danger)", outlineOffset: "-4px", zIndex: 1 };
        // The selected square is already filled in, and its marks need that color behind them.
        if (i !== selected) ring.backgroundColor = "color-mix(in srgb, var(--danger) 45%, var(--open))";
        cells[i].animate([ring, ring, {}], { duration: 500 });
        if (still) continue;
        cells[i].animate(
          [{ transform: "none" }, { transform: "translateX(-3px)" }, { transform: "translateX(3px)" }, { transform: "none" }],
          { duration: 180 },
        );
      }
    }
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
  const sounds = moveSounds(() => game.clashes(), () => options.clashes);

  function open(next: Signpost) {
    game?.free();
    game = next;
    size = game.size;
    dirs = game.directions();
    givens = game.givens();
    selected = -1;
    cursor = 0;
    endDrag();
    quiet();
    build();
    paint();
    persist();
    sounds();
  }

  function newGame(of = size) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game?.canUndo && !game.solved ? game.save() : null;
    open(new Signpost(of, options.corners, ...randomSeed()));
    if (previous) {
      announce("New puzzle");
      say("", {
        label: "Restore last puzzle",
        run: () => {
          const old = Signpost.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- Moves ---------- */
  function select(i: number, backward = false) {
    selected = i;
    back = backward;
    if (i >= 0) cursor = i;
    paint();
  }

  /** Send a pulse of light along the path, from arrow to arrow, 1 to the star. Each square's
      share of the wait is `--d`, and the styles for `.solved` do the rest. */
  function celebrate() {
    const path: number[] = [];
    game.numbers().forEach((n, i) => (path[n - 1] = i));
    const step = (PULSE_MS + PULSE_STEP_MS * path.length) / (path.length - 1);
    // The middle of a square's arrow, which leaves the numbers clear.
    const spot = (i: number) => [((i % size) + 0.67) * UNIT, (Math.floor(i / size) + 0.67) * UNIT];
    const wait = (k: number) => `--d:${Math.round(k * step)}ms`;
    path.forEach((i, k) => cells[i].style.setProperty("--d", `${Math.round(k * step)}ms`));

    // One smooth curve. It crosses each arrow halfway between the way in and the way out.
    const spots = path.map(spot);
    const ways = spots.slice(1).map(([x, y], k) => {
      const dx = x - spots[k][0], dy = y - spots[k][1], length = Math.hypot(dx, dy);
      return { x: dx / length, y: dy / length, swing: Math.min(length * SWING, MAX_SWING) };
    });
    const headings = spots.map((at, k) => {
      const way = ways[k - 1] ?? ways[k], out = ways[k] ?? way;
      const x = way.x + out.x, y = way.y + out.y, length = Math.hypot(x, y);
      if (length > 0.01) return [x / length, y / length];
      // Straight back the way it came: turn around on the side nearer the middle of the board.
      const center = (size * UNIT) / 2;
      const side = (center - at[0]) * -way.y + (center - at[1]) * way.x < 0 ? -1 : 1;
      return [-way.y * side, way.x * side];
    });

    /** Less of a swing near the edge, but the same way, so the curve stays smooth. */
    const aim = (at: number[], heading: number[], swing: number) => {
      const room = heading.map((h, axis) => (h > 0 ? size * UNIT - EDGE - at[axis] : at[axis] - EDGE) / Math.abs(h));
      const reach = Math.min(swing, ...room);
      return at.map((v, axis) => v + heading[axis] * reach);
    };

    const links = ways.map(({ swing }, k) => {
      const [from, to] = [spots[k], spots[k + 1]];
      const leave = aim(from, headings[k], swing);
      const arrive = aim(to, headings[k + 1].map((v) => -v), swing);
      const d = `M${from.join(" ")}C${[...leave, ...arrive, ...to].map((v) => v.toFixed(1)).join(" ")}`;
      return `<g style="${wait(k)}">${["halo", "glow", ""].map((c) => `<path class="${c}" pathLength="1" d="${d}"/>`).join("")}</g>`;
    });
    const [x, y] = spots[spots.length - 1];
    const pulse = boardEl.querySelector<SVGElement>(".sp-pulse")!;
    pulse.style.setProperty("--step", `${Math.round(step)}ms`);
    pulse.innerHTML = `${links.join("")}<circle style="${wait(path.length - 1)}" cx="${x}" cy="${y}" r="${1.6 * UNIT}"/>`;
  }

  function changed(sound: Sound) {
    quiet();
    if (game.solved) {
      selected = -1;
      celebrate();
      say("Solved!");
      play("win");
    }
    paint();
    persist();
    sounds(sound);
  }

  function link(from: number, to: number) {
    const before = game.next();
    const refusal = game.link(from, to);
    if (refusal) {
      flash([to], "deny");
      if (refusal === NO_ROOM) announce("Too few numbers");
      return;
    }
    selected = -1;
    changed("link");
    const now = game.next();
    flash(new Set([...now.keys()].filter((i) => now[i] !== before[i]).flatMap((i) => [i, now[i]])), "flash");
  }

  /** Link the selected square to one of its targets, whichever way it's going. */
  const linkTo = (i: number) => (back ? link(i, selected) : link(selected, i));

  /** A tap: link to this square if the selected one can, else select it. */
  function tap(i: number) {
    if (game.solved) return;
    if (i === selected) return select(-1);
    if (targets.includes(i)) return linkTo(i);
    select(i);
  }

  /** A right-click or a hold: link backward from this square, or unselect it if it already is. */
  function reverse(i: number) {
    if (game.solved) return;
    if (hint || wrong.size) quiet();
    if (i === selected && back) return select(-1);
    select(i, true);
    if (targets.length) announce("Backward");
    else stuck();
  }

  /** The button: the same square, the other way. */
  function turnAround() {
    if (!back) return reverse(selected);
    select(selected);
    announce("Forward");
  }

  /** The selected square has nowhere to go. If a link is in the way, show its other end. */
  function stuck() {
    const other = (back ? game.prev() : game.next())[selected];
    if (other !== NONE) flash([other], "flash");
    flash([selected], "deny");
    announce(other !== NONE ? "Already linked" : "No free squares");
  }

  function cut() {
    if (selected < 0) return;
    if (game.cut(selected)) changed("erase");
    else flash([selected], "deny");
  }

  function step(move: () => Uint32Array) {
    const touched = move();
    if (!touched.length) return;
    selected = -1;
    changed("undo");
    flash(touched, "flash");
  }
  const undo = () => step(() => game.undo());
  const redo = () => step(() => game.redo());

  /* ---------- Help ---------- */
  function check() {
    if (game.solved) return;
    quiet();
    selected = -1;
    wrong = new Set(game.mistakes());
    if (!wrong.size) {
      say("No mistakes");
    } else {
      say(wrong.size === 1 ? "1 wrong link" : `${wrong.size} wrong links`, {
        label: "Unlink",
        run: () => {
          game.cutMistakes();
          changed("erase");
        },
      });
    }
    paint();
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
    if (hint?.explained) return link(hint.from, hint.to);
    if (hint) {
      hint.explained = true;
      say(explain(hint), { label: "Link", run: nextHint }, dismiss);
      return paint();
    }
    quiet();
    selected = -1;
    const h = game.hint();
    if (!h) {
      // Nothing sound follows from a wrong link, so that comes first.
      say("Wrong link on the board", { label: "Show", run: check }, dismiss);
      return paint();
    }
    const [from, to, reason, ...crowded] = h;
    hint = { from, to, reason, crowded, explained: false };
    say(nudge(hint), { label: "Show", run: nextHint }, dismiss);
    paint();
  }

  /* ---------- Pointer ---------- */
  const cellAt = (e: PointerEvent) => {
    const r = boardEl.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * size);
    const y = Math.floor(((e.clientY - r.top) / r.height) * size);
    return x >= 0 && x < size && y >= 0 && y < size ? y * size + x : -1;
  };

  // A press that stays on its square is a tap. One that leaves it drags a link from there.
  // Pressing the right button, or holding still first, makes it go backward.
  // `again`: it already was, so letting go without dragging unselects the square.
  let drag: { id: number; from: number; over: number; moved: boolean; turned: boolean; again: boolean } | null = null;
  let hold: number | undefined;

  // While a drag is over a square it could link to, every square that would change
  // says what it would become.
  let ghost = -1;
  let ghosts: number[] = [];
  function showGhost(over: number) {
    if (over === ghost) return;
    if (ghosts.length) {
      const text = labels();
      for (const i of ghosts) {
        const c = cells[i];
        if (!c) continue;
        c.classList.remove("over", "bad", "ghost", "taken");
        c.querySelector("b")!.textContent = text[i];
      }
    }
    ghost = over;
    ghosts = [];
    if (over < 0) return;
    const p = back ? game.preview(over, selected) : game.preview(selected, over);
    if (!p) return;
    // Room is one of the rules, but the other kind of clash is only shown if asked for.
    const conflict = p[0] === NO_ROOM || (p[0] > 0 && options.clashes);
    const numbers = game.numbers();
    for (let k = 1; k < p.length; k += 5) {
      const [i, number, letter, place, bad] = p.subarray(k, k + 5);
      const b = cells[i].querySelector("b")!;
      const text = label(number, letter, place) || b.textContent!;
      const changes = text !== b.textContent;
      // Without room, every square listed is one that can't be placed. Otherwise, one that
      // wouldn't change is already placed, and is what the others can't connect to.
      const rejected = p[0] === NO_ROOM || changes;
      cells[i].classList.toggle("ghost", changes);
      cells[i].classList.toggle("bad", conflict && bad > 0 && rejected);
      b.textContent = text;
      ghosts.push(i);
      if (!conflict || !bad) continue;
      const placed = !rejected ? i : number ? numbers.indexOf(number) : -1;
      if (placed < 0) continue;
      cells[placed].classList.add("taken");
      ghosts.push(placed);
    }
    cells[over].classList.add("over");
    cells[over].classList.toggle("bad", conflict);
    ghosts.push(over);
  }

  function endDrag() {
    showGhost(-1);
    clearTimeout(hold);
    drag = null;
    preview.hidden = true;
    boardEl.classList.remove("dragging");
  }

  function showDrag(e: PointerEvent) {
    if (!drag) return;
    const { from, over } = drag;
    const r = boardEl.getBoundingClientRect();
    const locked = targets.includes(over);
    const middle = (i: number) => [(i % size) + 0.5, Math.floor(i / size) + 0.5];
    const near = middle(from);
    const far = locked ? middle(over) : [((e.clientX - r.left) / r.width) * size, ((e.clientY - r.top) / r.height) * size];
    // The line always runs the way the path does.
    const [[x1, y1], [tipX, tipY]] = back ? [far, near] : [near, far];
    // Stop the line short by the length of the head, so the tip lands on the spot.
    const length = Math.hypot(tipX - x1, tipY - y1);
    const keep = Math.max(0.01, length - HEAD) / Math.max(0.01, length);
    const x2 = x1 + (tipX - x1) * keep, y2 = y1 + (tipY - y1) * keep;
    Object.entries({ x1, y1, x2, y2 }).forEach(([k, v]) => line.setAttribute(k, String(v)));
    showGhost(locked ? over : -1);

    // A finger hides what's under it, so show both squares above it.
    if (e.pointerType === "mouse") return;
    const tile = (i: number) => {
      const copy = cells[i].cloneNode(true) as HTMLElement;
      copy.removeAttribute("id");
      return copy;
    };
    const onto = document.createElement("div");
    onto.className = "sp none";
    const pair = [tile(from), locked ? tile(over) : onto];
    preview.replaceChildren(...(back ? pair.reverse() : pair));
    preview.hidden = false;
    const w = preview.offsetWidth, h = preview.offsetHeight;
    const top = e.clientY - h - 56;
    // With no space above, go to whichever side has more.
    const beside = e.clientX > innerWidth / 2 ? e.clientX - w - 48 : e.clientX + 48;
    const left = top < 8 ? beside : e.clientX - w / 2;
    preview.style.left = `${Math.max(8, Math.min(innerWidth - w - 8, left))}px`;
    preview.style.top = `${Math.max(8, top)}px`;
  }

  boardEl.addEventListener("pointerdown", (e) => {
    const i = cellAt(e);
    if (drag || i < 0 || (e.button !== 0 && e.button !== 2) || !e.isPrimary || game.solved) return;
    boardEl.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, from: i, over: i, moved: false, turned: false, again: false };
    keys = false;
    const turn = () => {
      if (!drag) return;
      drag.turned = true;
      drag.again = i === selected && back;
      if (!drag.again) reverse(i);
    };
    if (e.button === 2) turn();
    else {
      hold = window.setTimeout(() => {
        turn();
        navigator.vibrate?.(8);
      }, LONG_PRESS_MS);
    }
  });
  boardEl.addEventListener("pointermove", (e) => {
    if (keys) {
      keys = false;
      paint();
    }
    if (!drag || e.pointerId !== drag.id) return;
    drag.over = cellAt(e);
    if (!drag.moved) {
      if (drag.over === drag.from) return;
      drag.moved = true;
      clearTimeout(hold);
      if (!drag.turned) {
        if (hint || wrong.size) quiet();
        select(drag.from);
        if (!targets.length) stuck();
      }
      boardEl.classList.toggle("dragging", targets.length > 0);
    }
    if (targets.length) showDrag(e);
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { from, moved, turned, again } = drag;
    const over = cellAt(e);
    endDrag();
    if (!moved) {
      if (!turned) tap(from);
      else if (again) reverse(from);
      return;
    }
    if (targets.includes(over)) return linkTo(over);
    // Anywhere else lets go of the square too. If it had nowhere to go, the drag already said so.
    const missed = over >= 0 && over !== from && targets.length > 0;
    select(-1);
    if (!missed) return;
    announce("Out of reach");
    flash([over], "deny");
  });
  boardEl.addEventListener("pointercancel", () => {
    if (drag?.moved) select(-1);
    endDrag();
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const el of [$(".topbar"), $(".sp-panel")]) el.addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target === dialog) return dialog.close(); // the backdrop
    const t = target.closest<HTMLElement>("[data-act], [data-size]");
    if (!t) return;
    if (t.dataset.size) return newGame(Number(t.dataset.size));
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": dialog.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "cut": cut(); break;
      case "turn": turnAround(); break;
      case "hint": nextHint(); break;
      case "check": check(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        selected = -1;
        if (game.restart()) changed("undo");
        break;
    }
  });

  // Pressing anywhere off the board, even beside the screen, unselects. The controls don't:
  // Unlink needs the selected square.
  function onPress(e: PointerEvent) {
    if (selected < 0 || drag) return;
    if (!(e.target as HTMLElement).closest(".sp-board, button, dialog")) select(-1);
  }
  document.addEventListener("pointerdown", onPress);

  bindOptions(dialog, OPTIONS_KEY, options, paint);

  /* ---------- Keyboard ---------- */
  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey) return;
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
      if (keys) {
        const x = ((cursor % size) + move[0] + size) % size;
        const y = (Math.floor(cursor / size) + move[1] + size) % size;
        cursor = y * size + x;
      }
      keys = true;
      paint();
      return e.preventDefault();
    }
    if (e.repeat && k !== "u" && k !== "r") return;
    switch (k) {
      case " ":
      case "Enter":
        keys = true;
        if (e.shiftKey) reverse(cursor);
        else tap(cursor);
        break;
      case "Backspace":
      case "Delete":
        if (selected < 0 && keys) selected = cursor;
        cut();
        break;
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": nextHint(); break;
      case "c": check(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        quiet();
        select(-1);
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  function restore(): Signpost | undefined {
    try {
      return Signpost.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
    } catch {
      return undefined;
    }
  }
  const saved = restore();
  open(saved && !saved.solved ? saved : new Signpost(saved?.size ?? 4, options.corners, ...randomSeed()));

  return () => {
    clearTimeout(hold);
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("pointerdown", onPress);
    game.free();
  };
}
