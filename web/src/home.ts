import { appearanceButton } from "./appearance";
import { CATEGORIES, GAMES, type Category, type Game } from "./games";
import { icons } from "./icons";
import { store } from "./ui";
import { bindUpdate, updateHtml } from "./update";

/* ---------- Pins ---------- */
const PINS_KEY = "dally.pins";

function loadPins(): Set<string> {
  try {
    const saved = JSON.parse(localStorage.getItem(PINS_KEY) ?? "[]");
    return new Set(Array.isArray(saved) ? saved : []);
  } catch {
    return new Set();
  }
}

/** Pinned games first, then the rest, each by name. */
const sorted = (pins: Set<string>) =>
  [...GAMES].sort((a, b) => Number(pins.has(b.id)) - Number(pins.has(a.id)) || a.name.localeCompare(b.name));

/* ---------- Beta games ---------- */
const BETA_KEY = "dally.beta";

function loadBeta(): boolean {
  try {
    return localStorage.getItem(BETA_KEY) === "on";
  } catch {
    return false;
  }
}

let beta = loadBeta();
const anyBeta = GAMES.some((g) => g.beta);

/** With no game in beta, it's grayed out but can still be reached, so that it can say why. */
const betaHtml = `
  <div class="beta">
    <label><span>Beta games</span><input type="checkbox" role="switch"${anyBeta ? "" : ` aria-disabled="true" aria-describedby="beta-tip"`} /></label>
    ${anyBeta ? "" : `<div class="tip" id="beta-tip" role="tooltip" hidden>No games currently in beta.</div>`}
  </div>`;

function bindBeta(root: HTMLElement, changed: () => void) {
  const wrap = root.querySelector<HTMLElement>(".beta")!;
  const box = wrap.querySelector("input")!;
  box.checked = beta;
  if (anyBeta) {
    box.addEventListener("change", () => {
      beta = box.checked;
      store(BETA_KEY, beta ? "on" : "off");
      changed();
    });
    return;
  }
  const tip = wrap.querySelector<HTMLElement>(".tip")!;
  const show = () => (tip.hidden = false);
  const hide = () => (tip.hidden = true);
  box.addEventListener("click", (e) => {
    e.preventDefault();
    show();
  });
  box.addEventListener("focus", show);
  box.addEventListener("blur", hide);
  box.addEventListener("keydown", (e) => e.key === "Escape" && hide());
  wrap.addEventListener("pointerenter", (e) => e.pointerType === "mouse" && show());
  wrap.addEventListener("pointerleave", (e) => e.pointerType === "mouse" && hide());
  // Not every phone gives a tapped switch the focus, so it may have none to lose.
  root.querySelector(".home")!.addEventListener("pointerdown", (e) => {
    if (!wrap.contains(e.target as Node)) hide();
  });
}

/* ---------- Categories ---------- */
type Choice = Category | "all";
const CHOICES: Record<Choice, string> = { all: "All", ...CATEGORIES };

/** Kept while Dally is open, for coming back from a game. It starts at All again next time, so
    no game seems to be missing. */
let shown: Choice = "all";

const isShown = (g: Game) => (beta || !g.beta) && (shown === "all" || g.category === shown);

const categoriesHtml = () => `
  <div class="segmented categories" role="group" aria-label="Category">${(Object.keys(CHOICES) as Choice[])
    .map((c) => `<button data-category="${c}" aria-pressed="${c === shown}">${CHOICES[c]}</button>`)
    .join("")}</div>`;

/* ---------- Cards ---------- */
const cardHtml = (game: Game) => {
  const { id, name, art } = game;
  return `
  <li class="game-card" data-game="${id}"${isShown(game) ? "" : " hidden"}>
    <div class="art" aria-hidden="true">${art()}</div>
    <div class="caption">
      <a href="#/${id}" draggable="false"><h2>${name}</h2>${game.beta ? `<span class="tag">Beta</span>` : ""}</a>
      <button class="pin" aria-label="Pin ${name}">${icons.pin}</button>
    </div>
  </li>`;
};

function bindShelf(root: HTMLElement, pins: Set<string>) {
  const shelf = root.querySelector<HTMLElement>(".shelf")!;
  const cards = new Map([...shelf.querySelectorAll<HTMLElement>(".game-card")].map((c) => [c.dataset.game!, c]));
  const paint = () =>
    cards.forEach((card, id) => {
      const pin = card.querySelector<HTMLElement>(".pin")!;
      pin.setAttribute("aria-pressed", String(pins.has(id)));
      pin.title = pins.has(id) ? "Unpin" : "Pin";
    });
  /** Makes a change to the shelf, and shows where each card went. */
  const arrange = (change: () => void) => {
    const showing = () => [...cards.values()].filter((c) => !c.hidden);
    const before = new Map(showing().map((c) => [c, c.getBoundingClientRect()]));
    change();
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    cards.forEach((card) => card.getAnimations().forEach((a) => a.cancel())); // from a change just before this one
    showing().forEach((card) => {
      const from = before.get(card);
      if (!from) return card.animate({ opacity: [0, 1] }, { duration: 300, easing: "ease-out" });
      const to = card.getBoundingClientRect();
      const [x, y] = [from.left - to.left, from.top - to.top];
      if (x || y) card.animate({ transform: [`translate(${x}px, ${y}px)`, "none"] }, { duration: 300, easing: "ease-out" });
    });
  };
  cards.forEach((card, id) => {
    const pin = card.querySelector<HTMLElement>(".pin")!;
    pin.addEventListener("click", () => {
      if (!pins.delete(id)) pins.add(id);
      store(PINS_KEY, JSON.stringify([...pins]));
      // Moving a card drops its focus. Only a keyboard needs the page to follow it.
      const keyboard = pin.matches(":focus-visible");
      paint();
      arrange(() => shelf.append(...sorted(pins).map((g) => cards.get(g.id)!)));
      pin.focus({ preventScroll: !keyboard });
    });
  });
  paint();

  const narrow = () => arrange(() => GAMES.forEach((g) => cards.get(g.id)!.toggleAttribute("hidden", !isShown(g))));
  bindBeta(root, narrow);
  const choices = root.querySelectorAll<HTMLElement>("[data-category]");
  choices.forEach((button) =>
    button.addEventListener("click", () => {
      shown = button.dataset.category as Choice;
      choices.forEach((b) => b.setAttribute("aria-pressed", String(b === button)));
      narrow();
    }),
  );
}

/* ---------- Screen ---------- */
export function renderHome(root: HTMLElement) {
  const pins = loadPins();
  root.innerHTML = `
    <main class="screen home">
      <header>
        <div class="wordmark"><img src="/icon.svg" alt="" />Dally</div>
        ${categoriesHtml()}
        <div class="header-actions">
          ${updateHtml}
          ${appearanceButton}
        </div>
      </header>
      <ul class="shelf" role="list" aria-label="Games">${sorted(pins).map(cardHtml).join("")}</ul>
      ${betaHtml}
      <footer>Bridges, Galaxies, Light Up, Loopy, Minesweeper, Signpost, Unequal, and Unruly draw on Simon Tatham's Portable Puzzle Collection (MIT). <a href="#/licenses">Licenses</a></footer>
    </main>`;
  bindUpdate(root);
  bindShelf(root, pins);
}
