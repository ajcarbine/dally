// Playing cards, for every card game. Numbered 0–51: suit × 13 + rank, aces 0, as in the Rust cores.
import "./cards.css";
import { front } from "./card-fronts";
import { suits } from "./icons";

const RANKS = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
const SUIT_NAMES = ["spades", "hearts", "clubs", "diamonds"];
export const suitOf = (c: number) => Math.floor(c / 13);
/** Higher is stronger, in the games where aces are high. */
export const strength = (c: number) => c % 13 || 13;
// The last character asks for plain text, not an emoji.
export const short = (c: number) => `${RANKS[c % 13]}${"♠♥♣♦"[suitOf(c)]}\uFE0E`;
export const spoken = (c: number) => `${RANKS[c % 13]} of ${SUIT_NAMES[suitOf(c)]}`;

/** Face up, until it has the class `down`. */
export function cardElement(c: number) {
  const el = document.createElement("div");
  el.className = `playing-card${suitOf(c) % 2 ? " red" : ""}`;
  el.dataset.card = String(c);
  el.innerHTML = `<div class="card-side"><span><b>${RANKS[c % 13]}</b>${suits[suitOf(c)]}</span>${front(suitOf(c), c % 13)}</div>`;
  return el;
}
