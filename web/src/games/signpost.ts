import "./signpost.css";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Signpost } from "../wasm";

// No timer, score, or mistake count: only the puzzle in play is saved.

const SIZES = [4, 5, 6, 7];
const SAVE_KEY = "dally.signpost.v1";
const OPTIONS_KEY = "dally.signpost.options";
const NONE = 255;

const OPTIONS = {
  sources: { label: "Mark squares that could lead to the selected one", on: true },
  clashes: { label: "Mark numbers that can't connect", on: true },
  corners: { label: "Start and finish in the corners (from the next puzzle)", on: true },
  left: { label: "Buttons on the left (wide screens)", on: false },
};

const KEYS = [
  ["Arrows", "Move"],
  ["Space", "Select or link"],
  ["Backspace", "Unlink"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["C", "Check"],
  ["N", "New puzzle"],
  ["Esc", "Clear the selection"],
];

// Codes from the Rust core.
const CONSECUTIVE = 0, ONE_WAY_OUT = 1;
const NO_ROOM = 2;

const DIRECTIONS = ["up", "up and right", "right", "down and right", "down", "down and left", "left", "up and left"];

/** Filled until it's used, then only an outline. */
const arrow = (dir: number, used: boolean) =>
  `<svg class="arrow${used ? " used" : ""}" viewBox="0 0 24 24" aria-hidden="true"><path transform="rotate(${dir * 45} 12 12)" d="M12 2.5l8 9h-4.7v10H8.7v-10H4z"/></svg>`;
const star = `<svg class="star" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.2l3 6.4 7 .9-5.1 4.8 1.3 6.9-6.2-3.4-6.2 3.4 1.3-6.9L2 9.5l7-.9z"/></svg>`;

interface Hint {
  from: number;
  to: number;
  reason: number;
  /** Squares only counting rules out. */
  crowded: number[];
  /** First press says where to look; the second explains. */
  explained: boolean;
}

function nudge(h: Hint): string {
  if (h.reason === CONSECUTIVE) return "The number after this one is already on the board.";
  const count = h.crowded.length ? " Count the numbers still missing." : "";
  return (h.reason === ONE_WAY_OUT ? "This arrow has only one place to go." : "Only one arrow can lead here.") + count;
}

function explain(h: Hint): string {
  if (h.reason === CONSECUTIVE) return "These numbers are consecutive, and the first points at the second.";
  if (h.reason === ONE_WAY_OUT) {
    return h.crowded.length
      ? "The numbers have no room for this arrow to lead to the crossed squares."
      : "This is the only free square the arrow reaches.";
  }
  return h.crowded.length
    ? "The numbers have no room for the crossed squares to lead here."
    : "This is the only unused arrow that could lead here.";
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
      ${optionsHtml(
        OPTIONS,
        `<button class="btn" data-act="restart">Start over</button>
         <ul class="sp-legend">
           <li>${arrow(2, false)} Arrow not used yet</li>
           <li>${arrow(2, true)} Arrow linked to the next square</li>
           <li><i class="dot"></i> Nothing leads here yet</li>
           <li>${star} The last square</li>
         </ul>`,
        KEYS,
      )}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".signpost");
  const boardEl = $(".sp-board");
  const preview = $(".sp-preview");
  const say = messageStrip(root);
  const dialog = $<HTMLDialogElement>(".options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, cutBtn, hintBtn, checkBtn] = ["undo", "redo", "cut", "hint", "check"].map(button);

  const options = loadOptions(OPTIONS_KEY, OPTIONS);
  let game!: Signpost;
  let size = 0;
  let dirs: Uint8Array = new Uint8Array();
  let givens: Uint8Array = new Uint8Array();
  let selected = -1;
  let targets: number[] = []; // squares the selected one could lead to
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
    boardEl.innerHTML = `<svg class="sp-line" viewBox="0 0 ${size} ${size}" aria-hidden="true"><line /></svg>`;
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
  function labels(): string[] {
    const numbers = game.numbers(), letters = game.letters(), places = game.places();
    return Array.from(numbers, (n, i) => {
      if (n) return String(n);
      if (!letters[i]) return "";
      return String.fromCharCode(96 + letters[i]) + (places[i] ? `+${places[i]}` : "");
    });
  }

  function paint() {
    const text = labels();
    const letters = game.letters(), next = game.next(), prev = game.prev();
    const solved = game.solved;
    const clashes = new Set(options.clashes ? game.clashes() : []);
    const explained = hint?.explained ? hint : null;
    targets = selected >= 0 ? [...game.targets(selected)] : [];
    const sources = selected >= 0 && options.sources ? [...game.sources(selected)] : [];
    // A nudge shows only the square to think about.
    const key = !hint ? [] : explained ? [hint.from, hint.to] : [hint.reason === CONSECUTIVE || hint.reason === ONE_WAY_OUT ? hint.from : hint.to];
    const last = size * size;

    cells.forEach((c, i) => {
      const used = next[i] !== NONE;
      const end = givens[i] === last;
      const loose = prev[i] === NONE && givens[i] !== 1;

      let cls = "sp";
      if (givens[i]) cls += " given";
      if (letters[i]) cls += ` chain c${(letters[i] - 1) % 8}`;
      if (i === selected) cls += " sel";
      if (targets.includes(i)) cls += " to";
      if (sources.includes(i)) cls += " from";
      if (keys && i === cursor) cls += " cursor";
      if (clashes.has(i)) cls += " clash";
      if (wrong.has(i)) cls += " wrong";
      if (key.includes(i)) cls += " key";
      if (explained?.crowded.includes(i)) cls += " out";
      c.className = cls;
      c.innerHTML = `<b>${text[i]}</b>${end ? star : arrow(dirs[i], used)}${loose ? `<i class="dot"></i>` : ""}`;

      const says = [
        `Row ${Math.floor(i / size) + 1}, column ${(i % size) + 1}`,
        text[i] ? (letters[i] ? `chain ${text[i].replace("+", " plus ")}` : text[i]) : "no number",
        end ? "the last square" : `points ${DIRECTIONS[dirs[i]]}, ${used ? "used" : "not used"}`,
      ];
      if (loose) says.push("nothing leads here yet");
      if (targets.includes(i)) says.push("can come next");
      if (sources.includes(i)) says.push("could lead to the selected square");
      if (clashes.has(i)) says.push("can't connect");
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
    root.querySelectorAll<HTMLButtonElement>("[data-size]").forEach((b) =>
      b.setAttribute("aria-pressed", String(Number(b.dataset.size) === size)),
    );
    screen.classList.toggle("left", options.left);
  }

  function flash(list: Iterable<number>, name: "flash" | "deny") {
    for (const i of list) {
      cells[i].getAnimations().forEach((a) => a.cancel());
      if (name === "flash") {
        cells[i].animate([{ backgroundColor: "var(--sp-flash)" }, {}], { duration: 500, easing: "ease-out" });
      } else if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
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
    if (!game.canUndo) say("Tap a square, then the one its arrow leads to. Link them all into one path.");
    paint();
    persist();
  }

  function newGame(of = size) {
    // Never ask "are you sure?"; just make it easy to go back.
    const previous = game?.canUndo && !game.solved ? game.save() : null;
    open(new Signpost(of, options.corners, ...randomSeed()));
    if (previous) {
      say("New puzzle started.", {
        label: "Go back",
        run: () => {
          const old = Signpost.load(previous);
          if (old) open(old);
        },
      });
    }
  }

  /* ---------- Moves ---------- */
  function select(i: number) {
    selected = i;
    if (i >= 0) cursor = i;
    paint();
  }

  function changed() {
    quiet();
    if (game.solved) {
      selected = -1;
      say("Solved!", { label: "New puzzle", run: () => newGame() });
    }
    paint();
    persist();
  }

  function link(from: number, to: number) {
    const before = game.next();
    const refusal = game.link(from, to);
    if (refusal) {
      flash([to], "deny");
      if (refusal === NO_ROOM) {
        quiet();
        say("Those don't fit together: too few numbers are free there.");
        paint();
      }
      return;
    }
    selected = -1;
    changed();
    const now = game.next();
    flash(new Set([...now.keys()].filter((i) => now[i] !== before[i]).flatMap((i) => [i, now[i]])), "flash");
  }

  /** A tap: link to this square if the selected arrow can go there, else select it. */
  function tap(i: number) {
    if (game.solved) return;
    if (i === selected) return select(-1);
    if (targets.includes(i)) return link(selected, i);
    select(i);
  }

  function cut() {
    if (selected < 0) return;
    if (game.cut(selected)) changed();
    else flash([selected], "deny");
  }

  function step(move: () => Uint32Array) {
    const touched = move();
    if (!touched.length) return;
    selected = -1;
    changed();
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
      say("Nothing wrong so far.");
    } else {
      const one = wrong.size === 1;
      say(one ? "This arrow leads to the wrong square." : "These arrows lead to the wrong squares.", {
        label: one ? "Unlink it" : "Unlink them",
        run: () => {
          game.cutMistakes();
          changed();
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
      say("Something already linked isn't right.", { label: "Show me", run: check }, dismiss);
      return paint();
    }
    const [from, to, reason, ...crowded] = h;
    hint = { from, to, reason, crowded, explained: false };
    say(nudge(hint), { label: "Show me", run: nextHint }, dismiss);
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
  let drag: { id: number; from: number; over: number; moved: boolean } | null = null;

  function endDrag() {
    drag = null;
    preview.hidden = true;
    boardEl.classList.remove("dragging");
    boardEl.querySelector(".sp.over")?.classList.remove("over");
  }

  function showDrag(e: PointerEvent) {
    if (!drag) return;
    const { from, over } = drag;
    const r = boardEl.getBoundingClientRect();
    const locked = targets.includes(over);
    const middle = (i: number) => [(i % size) + 0.5, Math.floor(i / size) + 0.5];
    const [x1, y1] = middle(from);
    const [x2, y2] = locked ? middle(over) : [((e.clientX - r.left) / r.width) * size, ((e.clientY - r.top) / r.height) * size];
    Object.entries({ x1, y1, x2, y2 }).forEach(([k, v]) => line.setAttribute(k, String(v)));
    cells.forEach((c, i) => c.classList.toggle("over", locked && i === over));

    // A finger hides what's under it, so show both squares above it.
    if (e.pointerType === "mouse") return;
    const tile = (i: number) => {
      const copy = cells[i].cloneNode(true) as HTMLElement;
      copy.removeAttribute("id");
      return copy;
    };
    const onto = document.createElement("div");
    onto.className = "sp none";
    preview.replaceChildren(tile(from), locked ? tile(over) : onto);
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
    if (i < 0 || e.button !== 0 || !e.isPrimary || game.solved) return;
    boardEl.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, from: i, over: i, moved: false };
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
      if (hint || wrong.size) quiet();
      select(drag.from);
      boardEl.classList.toggle("dragging", targets.length > 0);
    }
    if (targets.length) showDrag(e);
  });
  boardEl.addEventListener("pointerup", (e) => {
    if (drag?.id !== e.pointerId) return;
    const { from, moved } = drag;
    const over = cellAt(e);
    endDrag();
    if (!moved) {
      keys = false;
      return tap(from);
    }
    if (over < 0 || over === from) return select(-1);
    if (targets.includes(over)) link(from, over);
    else flash([from], "deny");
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
    if (!t) {
      if (!target.closest(".sp-board, .sp-panel, .topbar, dialog")) select(-1);
      return;
    }
    if (t.dataset.size) return newGame(Number(t.dataset.size));
    switch (t.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": dialog.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "cut": cut(); break;
      case "hint": nextHint(); break;
      case "check": check(); break;
      case "new": newGame(); break;
      case "restart":
        dialog.close();
        selected = -1;
        if (game.restart()) changed();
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
        tap(cursor);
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
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
