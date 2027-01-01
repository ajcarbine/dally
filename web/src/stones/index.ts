// Mancala's board and stones, made of something different in each theme. The page holds one set at
// a time, as SVG symbols: `mancala-slab`, which the board is cut from, `mancala-hollow`, the
// floor of a pit or a store, and the stones, `mancala-stone-0` to `mancala-stone-4`.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A theme whose file is missing gets the plain ones below.
import { themedSymbols } from "../theme";

/** How many kinds of stone there are. They only differ in looks. */
export const KINDS = 5;

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

const COLORS = ["#4f8f8b", "#d19a3c", "#b8566a", "#5874b0", "#84994a"];
const PLAIN = `<svg>
  <symbol id="mancala-slab" viewBox="0 0 1 1" preserveAspectRatio="none"><rect width="1" height="1" fill="#a98a66"/></symbol>
  <symbol id="mancala-hollow" viewBox="0 0 1 1" preserveAspectRatio="none"><rect width="1" height="1" fill="#6b5238"/></symbol>
  ${COLORS.map((c, i) => `<symbol id="mancala-stone-${i}" viewBox="-50 -50 100 100"><circle r="35" fill="${c}" stroke="#fff" stroke-opacity=".5" stroke-width="3"/></symbol>`).join("")}
</svg>`;

themedSymbols((theme) => files[`./${theme}.svg`] ?? PLAIN);

/** A stone, which fills whatever it's in. With `at`, it's for inside another SVG: its middle, and how wide it is. */
export function stone(kind: number, at?: [number, number, number]) {
  if (at) return `<use href="#mancala-stone-${kind}" x="${at[0] - at[2] / 2}" y="${at[1] - at[2] / 2}" width="${at[2]}" height="${at[2]}"/>`;
  return `<svg viewBox="0 0 1 1" aria-hidden="true"><use href="#mancala-stone-${kind}" width="1" height="1"/></svg>`;
}

/** The board, which stretches to fill whatever it's in. Standing upright, it's turned a quarter clockwise. */
export const slab = (upright: boolean) =>
  upright
    ? `<svg viewBox="0 0 300 850" preserveAspectRatio="none" aria-hidden="true"><use href="#mancala-slab" width="850" height="300" transform="translate(300) rotate(90)"/></svg>`
    : `<svg viewBox="0 0 850 300" preserveAspectRatio="none" aria-hidden="true"><use href="#mancala-slab" width="850" height="300"/></svg>`;

/** The floor of a pit or a store, which also stretches. */
export const hollow = `<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><use href="#mancala-hollow" width="100" height="100"/></svg>`;
