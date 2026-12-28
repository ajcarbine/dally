// The blocks in Shimmy, made of something different in each theme. The page holds one set at a
// time, as SVG symbols with the ids `block-0` to `block-7`: small, tall, wide, and then the main
// block in each of its shapes.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A theme whose file is missing gets the plain blocks below.
import { themedSymbols } from "../theme";

/** Squares across and down, for each symbol. */
const SHAPES = [[1, 1], [1, 2], [2, 1], [2, 2], [1, 2], [2, 1], [1, 3], [2, 3]];
/** The main block, by code from the Rust core. It's also the first symbol of it. */
export const MAIN = 3;

/** The symbol for a kind of block, by code from the Rust core, and the main block's shape. */
export const symbol = (kind: number, [w, h]: number[]) => (kind < MAIN ? kind : SHAPES.findIndex((s, i) => i >= MAIN && s[0] === w && s[1] === h));

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

const PLAIN = `<svg>${SHAPES.map(
  ([w, h], i) =>
    `<symbol id="block-${i}" viewBox="0 0 ${w * 100} ${h * 100}"><rect x="3" y="3" width="${w * 100 - 6}" height="${h * 100 - 6}" rx="13" fill="${i >= MAIN ? "#e9b949" : "#cfc4b4"}"/></symbol>`,
).join("")}</svg>`;

themedSymbols((theme) => files[`./${theme}.svg`] ?? PLAIN);

/** A block, which fills whatever it's in. With `at`, it's for inside another SVG, in squares. */
export function block(symbol: number, at?: [number, number]) {
  const [w, h] = SHAPES[symbol];
  if (at) return `<use href="#block-${symbol}" x="${at[0]}" y="${at[1]}" width="${w}" height="${h}"/>`;
  return `<svg viewBox="0 0 ${w} ${h}" aria-hidden="true"><use href="#block-${symbol}" width="${w}" height="${h}"/></svg>`;
}
