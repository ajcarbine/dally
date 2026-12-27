// What's on a card below its corner: the pips on number cards, and drawings on aces and face cards.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. Without them, aces and face cards show one large suit.
import "./index.css";
import { suits } from "../icons";

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });
const SUITS = ["spades", "hearts", "clubs", "diamonds"];
const COURTS = ["jack", "queen", "king"];
/** The suits without their <svg>, drawn on a 24 × 24 square. */
const shapes = suits.map((svg) => svg.replace(/<\/?svg[^>]*>/g, ""));

/** Rows of pips, from the top: how high, then how far across each one is. All on a 100 × 100 square. */
type Row = [y: number, ...xs: number[]];
/** For 2 to 10: how large the pips are, and their rows. None are upside down. */
const PIPS: [size: number, ...rows: Row[]][] = [
  [34, [34, 50], [75, 50]],
  [36, [34, 50], [74, 27, 73]],
  [33, [35, 29, 71], [75, 29, 71]],
  [29, [30, 24, 76], [55, 50], [80, 24, 76]],
  [27, [28, 31, 69], [55, 31, 69], [82, 31, 69]],
  [26, [28, 33, 67], [55, 18, 50, 82], [82, 33, 67]],
  [25, [28, 19, 50, 81], [55, 34, 66], [82, 19, 50, 81]],
  [25, [28, 19, 50, 81], [55, 19, 50, 81], [82, 19, 50, 81]],
  [22.5, [29, 26, 50, 74], [55, 14, 38, 62, 86], [81, 26, 50, 74]],
];

const pips = (suit: number, [size, ...rows]: (typeof PIPS)[number]) => {
  const one = (x: number, y: number) =>
    `<g transform="translate(${x - size / 2} ${y - size / 2}) scale(${size / 24})">${shapes[suit]}</g>`;
  return `<svg class="pips" viewBox="0 0 100 100" preserveAspectRatio="xMidYMax meet" fill="currentColor" aria-hidden="true">${rows
    .map(([y, ...xs]) => xs.map((x) => one(x, y)).join(""))
    .join("")}</svg>`;
};

/** `rank` is 0 for an ace, up to 12 for a king. */
export function front(suit: number, rank: number) {
  if (rank > 0 && rank < 10) return pips(suit, PIPS[rank - 1]);
  const drawing = files[`./${rank ? COURTS[rank - 10] : "ace"}-${SUITS[suit]}.svg`];
  // They start with a notice.
  return drawing ? drawing.slice(drawing.indexOf("<svg")) : pips(suit, [62, [66, 50]]);
}
