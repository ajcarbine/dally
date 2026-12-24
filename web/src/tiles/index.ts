// The faces of the Mahjong tiles, as SVG symbols with the ids `tile0` to `tile41`. They take
// their colors from --mj-ink, --mj-red, --mj-green, --mj-blue, and --mj-face, which mahjong.css
// sets for each theme.
//
// faces.svg is © We Deftly LLC, all rights reserved, and not under the MIT license: see LICENSE
// in this folder. Without it, the tiles get the plain faces below.
import { themedSymbols } from "../theme";

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

/** In the Rust core's order. */
export const NAMES = [
  ...["characters", "dots", "bamboo"].flatMap((suit) => Array.from({ length: 9 }, (_, n) => `${n + 1} of ${suit}`)),
  "East wind", "South wind", "West wind", "North wind",
  "Red dragon", "Green dragon", "White dragon",
  "Plum blossom", "Orchid", "Chrysanthemum", "Lotus",
  "Spring", "Summer", "Autumn", "Winter",
];
export const FLOWERS = 34, SEASONS = 38;

/** Two short lines of text. */
function plain() {
  const line = (text: string, y: number, size: number) =>
    `<text x="30" y="${y}" font-size="${size}" font-weight="800" text-anchor="middle" fill="var(--mj-ink)">${text}</text>`;
  return `<svg>${NAMES.map((name, i) => {
    const [first, last] = name.replace(" of", "").split(" ");
    return `<symbol id="tile${i}" viewBox="0 0 60 80">${line(first.slice(0, 5), 36, first.length > 1 ? 20 : 32)}${line((last ?? (i < SEASONS ? "flower" : "season")).slice(0, 6), 62, 15)}</symbol>`;
  }).join("")}</svg>`;
}

themedSymbols(() => files["./faces.svg"] ?? plain());

/** A tile's face, which fills whatever it's in. */
export const face = (i: number) => `<svg viewBox="0 0 60 80" aria-hidden="true"><use href="#tile${i}" width="60" height="80"/></svg>`;
