import { appearanceButton } from "./appearance";
import { GAMES, type Game } from "./games";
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
  GAMES.filter((g) => !g.unlisted).sort((a, b) => Number(pins.has(b.id)) - Number(pins.has(a.id)) || a.name.localeCompare(b.name));

const cardHtml = ({ id, name, about, art }: Game) => `
  <li class="game-card" data-game="${id}">
    <div class="art" aria-hidden="true">${art()}</div>
    <div class="caption">
      <a href="#/${id}" draggable="false"><h2>${name}</h2><p>${about}</p></a>
      <button class="pin" aria-label="Pin ${name}">${icons.pin}</button>
    </div>
  </li>`;

function bindShelf(shelf: HTMLElement, pins: Set<string>) {
  const cards = new Map([...shelf.querySelectorAll<HTMLElement>(".game-card")].map((c) => [c.dataset.game!, c]));
  const paint = () =>
    cards.forEach((card, id) => {
      const pin = card.querySelector<HTMLElement>(".pin")!;
      pin.setAttribute("aria-pressed", String(pins.has(id)));
      pin.title = pins.has(id) ? "Unpin" : "Pin";
    });
  const arrange = () => {
    const before = new Map([...cards.values()].map((c) => [c, c.getBoundingClientRect()]));
    shelf.append(...sorted(pins).map((g) => cards.get(g.id)!));
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    // Slide each card from where it was, so it's clear where the pinned one went.
    before.forEach((from, card) => {
      card.getAnimations().forEach((a) => a.cancel()); // from a pin just before this one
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
      arrange();
      pin.focus({ preventScroll: !keyboard });
    });
  });
  paint();
}

/* ---------- Screen ---------- */
export function renderHome(root: HTMLElement) {
  const pins = loadPins();
  root.innerHTML = `
    <main class="screen home">
      <header>
        <div class="wordmark"><img src="/icon.svg" alt="" />Dally</div>
        <div class="header-actions">
          ${updateHtml}
          ${appearanceButton}
        </div>
      </header>
      <ul class="shelf" role="list" aria-label="Games">${sorted(pins).map(cardHtml).join("")}</ul>
      <footer>Light Up, Loopy, Minesweeper, Signpost, and Unruly draw on Simon Tatham's Portable Puzzle Collection (MIT). <a href="#/licenses">Licenses</a></footer>
    </main>`;
  bindUpdate(root);
  bindShelf(root.querySelector<HTMLElement>(".shelf")!, pins);
}
