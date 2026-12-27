// The blocks in Shimmy, made of something different in each theme. The page holds one set at a
// time, as SVG symbols with the ids `block-0` to `block-3`: small, tall, wide, and large.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A theme whose file is missing gets the plain blocks below.
import { themedSymbols } from "../theme";

/** Squares across and down, by code from the Rust core. */
export const SIZES = [[1, 1], [1, 2], [2, 1], [2, 2]];

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

const PLAIN = `<svg>${SIZES.map(
  ([w, h], kind) =>
    `<symbol id="block-${kind}" viewBox="0 0 ${w * 100} ${h * 100}"><rect x="3" y="3" width="${w * 100 - 6}" height="${h * 100 - 6}" rx="13" fill="${kind === 3 ? "#e9b949" : "#cfc4b4"}"/></symbol>`,
).join("")}</svg>`;

themedSymbols((theme) => files[`./${theme}.svg`] ?? PLAIN);

/** A block, which fills whatever it's in. With `at`, it's for inside another SVG, in squares. */
export function block(kind: number, at?: [number, number]) {
  const [w, h] = SIZES[kind];
  if (at) return `<use href="#block-${kind}" x="${at[0]}" y="${at[1]}" width="${w}" height="${h}"/>`;
  return `<svg viewBox="0 0 ${w} ${h}" aria-hidden="true"><use href="#block-${kind}" width="${w}" height="${h}"/></svg>`;
}
