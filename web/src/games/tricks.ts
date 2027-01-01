// The table for games of tricks: you, and three computer players. What's particular to
// each game is in hearts.ts and spades.ts.
import "./tricks.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { cardElement, short, spoken, strength, suitOf } from "../cards";
import { icons } from "../icons";
import { play as playSound, type Sound } from "../sound";
import { bindOptions, loadOptions, messageHtml, messageStrip, optionsHtml, store } from "../ui";
import { randomSeed, Tricks } from "../wasm";

// The score lasts only as long as the game. No record of wins is kept.

/** By seat, clockwise. In Spades, North is your partner. */
export const NAMES = ["You", "West", "North", "East"];
/** How well a computer player plays, as the core numbers them. */
const LEVELS = ["Easy", "Medium", "Hard"];
const PLAYERS = [1, 2, 3];

export interface Rules {
  /** Its address, and how it's saved. */
  id: string;
  name: string;
  spades: boolean;
  /** The score that ends the game, and a shorter one. */
  ends: [number, number];
  /** What a seat shows under its name. It's only ever about this hand. */
  status: (game: Tricks, seat: number) => { html: string; label: string };
  /** The score for the game, which goes in the top corners: the left one, then the right if there are two. */
  scores: (game: Tricks) => { html: string; label: string }[];
  /** How the hand came out. */
  result: (game: Tricks) => string;
  message: (game: Tricks) => string;
  /** What a hint says about a card, given the cards already in the trick, and who's winning it. */
  why: (card: number, trick: number[], winning: number) => string;
}

/** The card that's winning a trick. */
export const best = (trick: number[], trumps: boolean) =>
  trick.reduce((a, b) => (suitOf(b) === suitOf(a) ? strength(b) > strength(a) : trumps && suitOf(b) === 0) ? b : a);

export const table = (heads: string[], rows: { name: string; cells: string[]; won: boolean }[]) => `
  <table>
    <thead><tr><td></td>${heads.map((h) => `<th scope="col">${h}</th>`).join("")}</tr></thead>
    <tbody>${rows.map(({ name, cells, won }) => `<tr class="${won ? "won" : ""}"><th scope="row">${name}</th>${cells.map((c) => `<td>${c}</td>`).join("")}</tr>`).join("")}</tbody>
  </table>`;

export const number = (n: number) => String(n).replace("-", "−");
export const signed = (n: number) => (n > 0 ? `+${n}` : number(n));

const PASS = 0, BID = 1, PLAY = 2, SCORED = 3, OVER = 4;
/** Between computer players' cards, and how long a finished trick stays. */
const TURN_MS = 520, TRICK_MS = 1300;
const FAN = 13;

const KEYS = [
  ["Arrows", "Move"],
  ["Space", "Play, pick, bid, or move on"],
  ["Enter", "The button above the tools"],
  ["U / R", "Undo / redo"],
  ["H", "Hint"],
  ["N", "New game"],
];

const list = (items: string[]) => (items.length < 3 ? items.join(" and ") : `${items.slice(0, -1).join(", ")}, and ${items.at(-1)}`);

export function mountTricks(root: HTMLElement, rules: Rules): () => void {
  const SAVE_KEY = `dally.${rules.id}`, OPTIONS_KEY = `dally.${rules.id}.options`;
  const OPTIONS = {
    short: { label: `Shorter game, to ${rules.ends[1]}`, on: false },
    wait: { label: "Wait for a tap after each trick", on: false },
  };
  const levelRow = (s: number) => {
    const partner = rules.spades && s === 2;
    return `<div class="tr-level"><span>${NAMES[s]}${partner ? "<small>Partner</small>" : ""}</span>
      <div class="segmented" role="group" aria-label="${NAMES[s]}${partner ? ", your partner" : ""}">${LEVELS.map((l, i) => `<button data-player="${s}" data-level="${i}">${l}</button>`).join("")}</div></div>`;
  };
  const tool = (act: string, icon: string, label: string, key: string, cls = "") =>
    `<button class="btn ${cls}" data-act="${act}" title="${label} (${key})" aria-label="${label}">${icon}<span class="label">${label}</span></button>`;

  root.innerHTML = `
    <main class="screen game tricks">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>${rules.name}</h1>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="tr-table" role="application" aria-label="${rules.name} table" tabindex="0">
        ${NAMES.map((name, s) => `<div class="tr-seat" data-seat="${s}" role="img"><span class="name">${name}${s ? `<i class="tr-bars"><i></i><i></i><i></i></i>` : ""}</span><span class="status"></span></div>`).join("")}
        ${`<div class="tr-score" role="img"></div>`.repeat(rules.spades ? 2 : 1)}
        ${rules.spades ? `<div class="tr-dealer" aria-hidden="true">D</div>` : ""}
        <div class="tr-bids" role="group" aria-label="Your bid">${Array.from({ length: 14 }, (_, n) => `<button class="btn" data-bid="${n}">${n || "Nil"}</button>`).join("")}</div>
        <div class="tr-result"></div>
      </div>
      <div class="sr-only" data-live aria-live="polite"></div>
      <div class="sr-only" data-log role="log"></div>
      ${messageHtml}
      <div class="toolbar">
        ${tool("undo", icons.undo, "Undo", "U")}
        ${tool("redo", icons.redo, "Redo", "R")}
        ${tool("hint", icons.hint, "Hint", "H")}
        ${tool("new", icons.refresh, "New game", "N", "primary")}
      </div>
      ${optionsHtml(OPTIONS, `<button class="btn" data-act="restart">Start over</button>`, KEYS, PLAYERS.map(levelRow).join(""))}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".tricks");
  const tableEl = $(".tr-table");
  const bidsEl = $(".tr-bids");
  const resultEl = $(".tr-result");
  const liveEl = $("[data-live]");
  const logEl = $("[data-log]");
  const seatEls = [...root.querySelectorAll<HTMLElement>(".tr-seat")];
  const scoreEls = [...root.querySelectorAll<HTMLElement>(".tr-score")];
  const dealerEl = root.querySelector<HTMLElement>(".tr-dealer");
  const levelBtns = [...root.querySelectorAll<HTMLButtonElement>("[data-level]")];
  const bidBtns = [...root.querySelectorAll<HTMLButtonElement>("[data-bid]")];
  const say = messageStrip(root);
  const dialog = $<HTMLDialogElement>(".options");
  const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`);
  const [undoBtn, redoBtn, hintBtn] = ["undo", "redo", "hint"].map(button);
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const options = loadOptions(OPTIONS_KEY, OPTIONS);

  const cards = Array.from({ length: 52 }, (_, c) => cardElement(c));
  // Face-down cards keep an order of their own, so where one comes from gives nothing away.
  const shuffled = (a: number, b: number) => ((a * 29 + 7) % 53) - ((b * 29 + 7) % 53);
  tableEl.prepend(...cards);

  let game!: Tricks;
  /** Your cards, in the order they're shown. */
  let hand: number[] = [];
  let legal = new Set<number>();
  /** Chosen to pass. */
  let picks = new Set<number>();
  /** A finished trick is still on the table. */
  let linger = false;
  /** The game that New game replaced, until you do something in the new one. */
  let previous: Uint8Array | null = null;
  let hint: number[] | null = null;
  let cursor = -1; // in your hand, or among the bids; only while the keyboard is in use
  let timer: number | undefined;

  const yours = () => game.turn === 0 && !linger;
  /** Each seat and its card, for the trick on the table. */
  function trick() {
    const flat = linger ? game.lastTrick() : game.trick();
    return Array.from({ length: flat.length / 2 }, (_, i) => ({ seat: flat[i * 2], card: flat[i * 2 + 1] }));
  }

  /* ---------- Layout ---------- */
  // Measurements, in pixels.
  let W = 0, H = 0, w = 0, h = 0, perRow = 13, strip = 0, rowStep = 0, lift = 0, handTop = 0;
  const MINI = 0.42;
  const PLATE_W = 88;
  /** What the scores in the corners take up when they go across, and when Hearts' go down. */
  const ACROSS = 42, DOWN = 78;
  let plateH = 44;
  let fanStep = 5;
  /** Short and wide, as on a phone held sideways: cards go beside the names, not above. */
  let flat = false;
  const fanW = () => fanStep * (FAN - 1) + w * MINI;

  function fit() {
    if (!game) return;
    [W, H] = [tableEl.clientWidth, tableEl.clientHeight];
    // One row, if every card can show enough to tap. Otherwise two.
    w = Math.floor(Math.min(104, H / 4.9));
    perRow = (W - w) / 12 >= 44 ? 13 : 7;
    if (perRow === 7) w = Math.floor(Math.min(74, H / 6, W / 5.4));
    h = Math.round(w * 1.42);
    strip = Math.min(w * 1.04, (W - w) / (perRow - 1));
    rowStep = perRow === 7 ? h * 0.62 : 0;
    lift = Math.round(h * 0.1);
    handTop = H - h - rowStep;
    fanStep = (PLATE_W - w * MINI) / (FAN - 1);
    flat = H < 420 && W >= 500;
    // With hardly any height, names and what's under them share a line, or the scores get smaller.
    plateH = 44;
    const cramped = flat ? middle().bottom < ACROSS + plateH * 2 : fan(1).y < DOWN;
    if (flat && cramped) plateH = 28;
    tableEl.classList.toggle("flat", flat);
    tableEl.classList.toggle("cramped", cramped);
    tableEl.style.setProperty("--w", `${w}px`);
    tableEl.style.setProperty("--h", `${h}px`);
    seatEls.forEach((el, s) => {
      const { x, y } = plate(s);
      el.style.transform = `translate(${x}px, ${y}px)`;
    });
    // Over your own name, which has nothing to say yet.
    bidsEl.style.bottom = `${H - handTop + lift + 6}px`;
    paint(false);
  }

  const miniH = () => h * MINI;
  /** The middle of the table: what's between North and your hand. */
  function middle() {
    const top = (flat ? Math.max(plateH, miniH()) : plateH + miniH() + 4) + 6;
    return { top, bottom: handTop - lift - 6 };
  }
  function plate(seat: number) {
    const { top, bottom } = middle();
    if (seat === 0) return { x: 0, y: bottom - plateH };
    if (seat === 2) return flat ? { x: W / 2 + 4, y: 0 } : { x: (W - PLATE_W) / 2, y: miniH() + 4 };
    const x = seat === 1 ? 0 : W - PLATE_W;
    // Clear of the scores in the corners, and of your own name.
    if (flat) return { x, y: ACROSS };
    return { x, y: Math.max(top - 6, (top + bottom) / 2 - plateH - 20) + miniH() / 2 };
  }
  const CHIP = 22;
  /** On the outer corner of the dealer's name, where no card is played. */
  function dealerSpot() {
    const seat = game.dealer;
    const { x, y } = plate(seat);
    // The bids cover your name, so go above them.
    if (seat === 0 && yours() && game.phase === BID) return { x: (W - bidsEl.offsetWidth) / 2, y: y + plateH - bidsEl.offsetHeight - CHIP - 6 };
    const out = plateH < 44 ? 12 : 5; // further, where the name takes up the whole height
    return { x: seat > 1 ? x + PLATE_W - CHIP + out : x - out, y: flat ? y + plateH - CHIP + 7 : y - 7 };
  }
  function fan(seat: number) {
    const { x, y } = plate(seat);
    if (!flat) return { x, y: y - miniH() - 4 };
    return { x: seat === 1 ? PLATE_W + 6 : x - 6 - fanW(), y: y + (plateH - miniH()) / 2 };
  }
  /** Where a card in your hand goes. */
  function spot(i: number, n: number) {
    // The top row fills first, so both stay about as long.
    const rows = perRow === 7 && n > 7 ? 2 : 1;
    const first = rows === 2 ? Math.ceil(n / 2) : n;
    const row = i < first ? 0 : 1;
    const count = row ? n - first : first;
    const at = row ? i - first : i;
    const left = (W - (count - 1) * strip - w) / 2;
    return { x: left + at * strip, y: handTop + (rows === 1 ? rowStep : row * rowStep), row, first };
  }
  function center(seat: number) {
    const { top, bottom } = middle();
    const y = (top + bottom - h) / 2, x = (W - w) / 2;
    const dy = Math.min(h * 0.44, (bottom - top - h) / 2);
    // With little height to overlap in, spread out instead.
    const dx = w * (dy < h * 0.3 ? 1.04 : 0.72);
    return [{ x, y: y + dy }, { x: x - dx, y }, { x, y: y - dy }, { x: x + dx, y }][seat];
  }

  /* ---------- Painting ---------- */
  // Suits in alternating colors, low to high.
  const SUIT_ORDER = [2, 1, 0, 3];
  const inOrder = (a: number, b: number) => SUIT_ORDER[suitOf(a)] - SUIT_ORDER[suitOf(b)] || strength(a) - strength(b);
  let wasDown = new Set<number>();

  function paint(animate = true) {
    hand = [...game.holds(0)].sort(inOrder);
    legal = new Set(game.legal());
    tableEl.classList.toggle("still", !animate);
    const down = new Set<number>();
    const put = (c: number, x: number, y: number, z: number, cls: string, scale = 1) => {
      const el = cards[c];
      el.style.transform = `translate(${x}px, ${y}px) scale(${scale})`;
      el.style.zIndex = String(z);
      el.classList.remove("mine", "off", "down", "gone", "won");
      if (cls) el.classList.add(...cls.split(" "));
      if (cls === "down") down.add(c);
      else if (animate && wasDown.has(c) && cls !== "gone" && !still.matches) {
        el.firstElementChild!.animate([{ transform: "scaleX(0)" }, { transform: "none" }], { duration: 200, easing: "ease-out" });
      }
    };

    const placed = new Set<number>();
    const place = (c: number, ...rest: [number, number, number, string, number?]) => {
      placed.add(c);
      put(c, ...rest);
    };
    const up = game.turn === 0 && game.phase === PLAY; // even while the last trick is still there
    hand.forEach((c, i) => {
      const { x, y } = spot(i, hand.length);
      const raised = picks.has(c) || (up && legal.has(c));
      place(c, x, y - (raised ? lift : 0), 20 + i, up && !legal.has(c) ? "mine off" : "mine");
    });
    for (const s of [1, 2, 3]) {
      const { x, y } = fan(s);
      const held = [...game.holds(s)].sort(shuffled);
      const left = x + ((FAN - held.length) * fanStep) / 2;
      held.forEach((c, i) => place(c, left + i * fanStep, y, i + 1, "down", MINI));
    }
    const on = trick();
    on.forEach(({ seat, card }) => {
      const { x, y } = center(seat);
      // Yours over the sides, and those over North's, so every corner shows.
      place(card, x, y, [63, 61, 60, 62][seat], linger && seat === game.taker ? "won" : "");
    });
    // The rest have been taken. The last ones go to whoever took them.
    const to = plate(Math.max(0, game.taker));
    for (let c = 0; c < 52; c++) if (!placed.has(c)) put(c, to.x + (PLATE_W - w) / 2, to.y + (plateH - h) / 2, 0, "gone", 0.3);
    wasDown = down;

    // Only worth showing if they differ.
    const mixed = PLAYERS.some((s) => game.level(s) !== game.level(1));
    tableEl.classList.toggle("mixed", mixed);
    seatEls.forEach((el, s) => {
      const { html, label } = rules.status(game, s);
      const more = [s && mixed ? LEVELS[game.level(s)].toLowerCase() : "", rules.spades && s === game.dealer ? "dealer" : "", label];
      el.querySelector(".status")!.innerHTML = html;
      el.setAttribute("aria-label", [NAMES[s], ...more.filter(Boolean)].join(", "));
      if (s) el.dataset.plays = String(game.level(s));
      el.classList.toggle("turn", !linger && game.phase < SCORED && game.turn === s);
    });
    rules.scores(game).forEach(({ html, label }, i) => {
      scoreEls[i].innerHTML = html;
      scoreEls[i].setAttribute("aria-label", label);
    });
    const ended = !linger && game.phase >= SCORED;
    tableEl.classList.toggle("bidding", yours() && game.phase === BID);
    tableEl.classList.toggle("ended", ended);
    if (dealerEl) {
      const { x, y } = dealerSpot();
      dealerEl.style.transform = `translate(${x}px, ${y}px)`;
    }
    resultEl.innerHTML = ended ? rules.result(game) : "";
    mark();

    undoBtn.disabled = !game.canUndo;
    redoBtn.disabled = !game.canRedo;
    hintBtn.disabled = !(game.turn === 0 && game.phase <= PLAY);
  }

  function mark() {
    const bidding = yours() && game.phase === BID;
    cards.forEach((el, c) => {
      el.classList.toggle("hint", !bidding && !!hint?.includes(c));
      el.classList.toggle("cursor", !bidding && cursor >= 0 && hand[cursor] === c);
    });
    // Until you've played one, show which cards were passed to you.
    const fresh = game.phase === PLAY && hand.length === 13 ? [...game.received()] : [];
    cards.forEach((el, c) => el.classList.toggle("new", fresh.includes(c)));
    bidBtns.forEach((el, n) => {
      el.classList.toggle("hint", bidding && !!hint && hint[0] === n);
      el.classList.toggle("cursor", bidding && cursor === n);
    });
  }

  /* ---------- Saving ---------- */
  const persist = () => store(SAVE_KEY, toB64(game.save()));

  function saved(): Tricks | undefined {
    try {
      const old = Tricks.load(fromB64(localStorage.getItem(SAVE_KEY) ?? ""));
      if (old?.spades === rules.spades) return old;
      old?.free();
    } catch {
      // Nothing saved, or nothing readable.
    }
    return undefined;
  }

  function open(next: Tricks, replaced: Uint8Array | null = null) {
    clearTimeout(timer);
    // How they play is up to you, whichever game it is.
    if (game) PLAYERS.forEach((s) => next.setLevel(s, game.level(s)));
    game?.free();
    game = next;
    markLevels();
    previous = replaced;
    logEl.replaceChildren();
    settle();
    fit();
    persist();
    carryOn();
  }

  function newGame() {
    // Never ask "are you sure?"; just make it easy to go back.
    open(new Tricks(rules.spades, options.short, ...randomSeed()), game?.canUndo && game.phase !== OVER ? game.save() : null);
    playSound("deal");
  }

  /* ---------- Levels ---------- */
  function markLevels() {
    levelBtns.forEach((b) => b.setAttribute("aria-pressed", String(game.level(Number(b.dataset.player)) === Number(b.dataset.level))));
  }
  /** From that player's next move. They wait while Options is open. */
  function setLevel(seat: number, level: number) {
    game.setLevel(seat, level);
    markLevels();
    paint();
    persist();
  }

  /* ---------- Messages ---------- */
  function comment() {
    if (hint) return;
    if (previous) {
      const old = previous;
      return say("New game dealt.", { label: "Go back", run: () => {
        const back = Tricks.load(old);
        if (back) open(back);
      } });
    }
    if (linger) return options.wait ? say(`${NAMES[game.taker]} took the trick.`, { label: "Next", run: moveOn }) : say("");
    if (game.phase === SCORED) return say(rules.message(game), { label: "Next hand", run: deal });
    if (game.phase === OVER) return say(rules.message(game), { label: "New game", run: newGame });
    if (game.phase === PASS && game.turn === 0) {
      const to = NAMES[game.passTo];
      return picks.size === 3 ? say("", { label: `Pass to ${to}`, run: pass }) : say(`Pick 3 cards to pass to ${to}.`);
    }
    if (yours() && game.phase === BID) return say("Your bid");
    if (game.phase === PLAY && hand.length === 13) {
      const got = game.received();
      if (got.length) return say(`${NAMES[4 - game.passTo]} passed you ${list([...got].sort(inOrder).map((c) => `the ${short(c)}`))}.`);
      if (!rules.spades && !game.trick().length) return say("No passing this hand.");
    }
    say("");
  }

  /** For screen readers: what the computer players do. */
  function log(text: string) {
    const line = document.createElement("p");
    line.textContent = text;
    logEl.append(line);
    while (logEl.childElementCount > 20) logEl.firstElementChild!.remove();
  }

  /* ---------- Turns ---------- */
  /** Forget anything that belonged to the position before. */
  function settle() {
    clearTimeout(timer);
    linger = false;
    hint = null;
    picks.clear();
    cursor = -1;
  }

  /** Do something soon, but not behind Options or Appearance. */
  function later(run: () => void, ms: number) {
    timer = window.setTimeout(() => (document.querySelector("dialog[open]") ? later(run, ms) : run()), ms);
  }

  /** Wait a moment, then let the next thing happen. */
  function carryOn() {
    clearTimeout(timer);
    comment();
    if (linger) {
      if (!options.wait) later(sweep, TRICK_MS);
    } else if (game.turn > 0) {
      // They all pass at once, and a hand that's just been passed needs a look first.
      const first = game.phase === PLAY && !game.trick().length && !game.lastTrick().length;
      later(step, game.phase === PASS ? 0 : first ? TRICK_MS : TURN_MS);
    }
  }

  /** Call before any move, for what `moved` needs to know. */
  const before = () => ({ seat: game.turn, phase: game.phase, broken: game.broken });
  /** Call after it, with what `before` said. */
  function moved({ seat, phase, broken }: ReturnType<typeof before>) {
    if (phase === PLAY) {
      playSound("card");
      if (game.broken && !broken) playSound("break");
      const now = game.trick();
      linger = !now.length;
      const flat = linger ? game.lastTrick() : now;
      if (seat) log(`${NAMES[seat]}: ${spoken(flat.at(-1)!)}`);
      if (linger) log(`${NAMES[game.taker]} took the trick`);
    } else if (phase === BID && seat) {
      playSound("place");
      log(`${NAMES[seat]} bid ${game.bids()[seat] || "nil"}`);
    }
  }

  function step() {
    const was = before();
    if (!game.step()) return;
    moved(was);
    // Nothing to see until all three have passed.
    if (was.phase !== PASS || game.phase !== PASS) paint();
    persist();
    carryOn();
  }

  function sweep() {
    linger = false;
    paint();
    if (game.phase === OVER) playSound(game.winners().includes(0) ? "win" : "lost");
    carryOn();
  }

  /** Skip the waiting: to the end of the trick, or your turn. */
  function moveOn() {
    if (linger) return sweep();
    if (game.turn <= 0) return;
    clearTimeout(timer);
    while (!linger && game.turn > 0) {
      const was = before();
      if (!game.step()) break;
      moved(was);
    }
    paint();
    persist();
    carryOn();
  }

  /** After something you did. */
  function did(ok: boolean) {
    if (!ok) return false;
    clearTimeout(timer);
    hint = null;
    previous = null;
    paint();
    persist();
    carryOn();
    return true;
  }

  function play(card: number) {
    if (game.turn !== 0 || game.phase !== PLAY) return false;
    if (!legal.has(card)) {
      if (!still.matches) {
        cards[card].firstElementChild!.animate(
          [{ transform: "none" }, { transform: "translateX(-4px)" }, { transform: "translateX(4px)" }, { transform: "none" }],
          { duration: 180 },
        );
      }
      return false;
    }
    const was = before();
    if (!game.play(card)) return false;
    if (cursor >= hand.length - 1) cursor = hand.length - 2;
    moved(was);
    return did(true);
  }

  function pick(card: number) {
    if (!picks.delete(card) && picks.size < 3) picks.add(card);
    hint = null;
    previous = null;
    paint();
    comment();
  }

  function pass() {
    const cards = Uint8Array.from(picks);
    if (!game.pass(cards)) return;
    playSound("card");
    picks.clear();
    cursor = -1;
    did(true);
  }

  function bid(n: number) {
    if (!yours() || !game.bid(n)) return;
    playSound("place");
    cursor = -1;
    did(true);
  }

  function deal() {
    if (game.phase !== SCORED || !game.deal()) return;
    playSound("deal");
    settle();
    did(true);
  }

  function travel(go: () => boolean, sound: Sound = "undo") {
    if (!go()) return;
    playSound(sound);
    settle();
    did(true);
  }
  const undo = () => travel(() => game.undo());
  const redo = () => travel(() => game.redo());

  /* ---------- Hints ---------- */
  function showHint() {
    if (hint) return takeHint();
    if (linger && game.turn === 0) sweep();
    const next = game.hint();
    if (!next?.length) return;
    hint = [...next];
    picks.clear();
    paint();
    const on = trick().map(({ card }) => card);
    say(
      game.phase === PASS ? `Pass ${list(hint.sort(inOrder).map((c) => `the ${short(c)}`))}.`
      : game.phase === BID ? (hint[0] ? `Bid ${hint[0]}. That's about what your hand should take.` : "Bid nil. Your hand could lose every trick.")
      : legal.size === 1 ? `You can only play the ${short(hint[0])}.`
      : rules.why(hint[0], on, game.winning),
      { label: "Do it", run: takeHint },
      dismiss,
    );
  }

  function takeHint() {
    if (!hint) return;
    const [first] = hint;
    if (game.phase === PLAY) return void play(first);
    if (game.phase === BID) return bid(first);
    picks = new Set(hint);
    pass();
  }

  /** Back to how things were before asking. */
  const dismiss = {
    label: "Dismiss hint",
    dismiss: true,
    run: () => {
      hint = null;
      mark();
      comment();
    },
  };

  /* ---------- Pointer ---------- */
  tableEl.addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    const bidBtn = t.closest<HTMLElement>("[data-bid]");
    if (bidBtn) return bid(Number(bidBtn.dataset.bid));
    if (cursor >= 0 && e.detail) {
      cursor = -1;
      mark();
    }
    const el = t.closest<HTMLElement>(".playing-card.mine");
    const card = el ? Number(el.dataset.card) : -1;
    if (card >= 0 && game.phase === PASS && game.turn === 0) return pick(card);
    // With a trick still on the table, a card you can lead goes straight to the next one.
    if (card >= 0 && game.turn === 0 && game.phase === PLAY && (!linger || legal.has(card))) return void play(card);
    moveOn();
  });

  // Clicking controls shouldn't take focus: Space would then press the button again.
  for (const sel of [".topbar", ".message", ".toolbar", ".tr-bids"]) $(sel).addEventListener("mousedown", (e) => e.preventDefault());

  // On the screen, not `root`, which outlives it.
  screen.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target === dialog) return dialog.close(); // the backdrop
    const level = target.closest<HTMLElement>("[data-level]");
    if (level) return setLevel(Number(level.dataset.player), Number(level.dataset.level));
    switch (target.closest<HTMLElement>("[data-act]")?.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options": dialog.showModal(); break;
      case "close": dialog.close(); break;
      case "undo": undo(); break;
      case "redo": redo(); break;
      case "hint": showHint(); break;
      case "new": newGame(); break;
      case "restart": dialog.close(); travel(() => game.restart(), "deal"); break;
    }
  });
  // Whether to wait for a tap may have changed.
  dialog.addEventListener("close", carryOn);

  bindOptions(dialog, OPTIONS_KEY, options, (name) => {
    if (name === "short" && !game.canUndo) newGame();
    else if (name === "short" && game.short !== options.short) {
      dialog.addEventListener("close", () => say(`Your next game will end at ${rules.ends[Number(options.short)]}.`), { once: true });
    }
  });

  /* ---------- Keyboard ---------- */
  function move(dx: number, dy: number) {
    const bidding = yours() && game.phase === BID;
    const n = bidding ? bidBtns.length : hand.length;
    if (!n) return;
    if (cursor < 0) cursor = 0;
    else if (dx) cursor = (cursor + dx + n) % n;
    else {
      const first = bidding ? 7 : spot(0, n).first;
      const next = cursor + dy * first;
      if (first < n) cursor = Math.max(0, Math.min(n - 1, dy > 0 === cursor < first ? next : cursor));
    }
    mark();
    liveEl.textContent = bidding
      ? `Bid ${cursor || "nil"}`
      : `${spoken(hand[cursor])}${picks.has(hand[cursor]) ? ", picked" : game.turn === 0 && game.phase === PLAY && !legal.has(hand[cursor]) ? ", can't be played" : ""}`;
  }

  function press() {
    if (!yours()) return moveOn();
    if (game.phase === SCORED) return deal();
    if (cursor < 0) return move(1, 0);
    if (game.phase === BID) return bid(cursor);
    if (game.phase === PASS) pick(hand[cursor]);
    else play(hand[cursor]);
    if (game.phase === PASS && game.turn === 0) liveEl.textContent = `${picks.size} of 3 picked`;
  }

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function onKey(e: KeyboardEvent) {
    if (document.querySelector("dialog[open]") || e.altKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.metaKey || e.ctrlKey) {
      if (k === "z") e.shiftKey ? redo() : undo();
      else if (k === "y") redo();
      else return;
      return e.preventDefault();
    }
    if ((k === " " || k === "Enter") && (e.target as HTMLElement).closest?.("button, a")) return;
    if (ARROWS[k]) {
      move(...ARROWS[k]);
      return e.preventDefault();
    }
    if (e.repeat && !["u", "r"].includes(k)) return;
    switch (k) {
      case " ": press(); break;
      case "Enter": {
        const action = root.querySelector<HTMLButtonElement>(".message-actions .btn:not(.ghost)");
        if (action) action.click();
        else press();
        break;
      }
      case "u": undo(); break;
      case "r": redo(); break;
      case "h": showHint(); break;
      case "n": newGame(); break;
      case "Escape":
        if (say.dismiss()) break;
        cursor = -1;
        mark();
        break;
      default: return;
    }
    e.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  /* ---------- Start ---------- */
  const ro = new ResizeObserver(fit);
  ro.observe(tableEl);
  const old = saved();
  if (old) open(old);
  else newGame();

  return () => {
    clearTimeout(timer);
    ro.disconnect();
    document.removeEventListener("keydown", onKey);
    game.free();
  };
}
