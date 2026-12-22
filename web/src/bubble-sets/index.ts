// A set of six bubbles for each theme. The page holds one set at a time, as SVG symbols with
// the ids `bubble-1` to `bubble-6`, and swaps it when the theme changes. So whatever draws a
// bubble only refers to its number.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A theme whose file is missing gets the plain bubbles below.
import type { ThemeName } from "../theme";

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

/** The last color differs: the first five are the same in every set. */
const SETS: Record<ThemeName, { file: string; last: string }> = {
  dalliance: { file: "marbles", last: "cyan" },
  amethyst: { file: "gems", last: "pink" },
  ember: { file: "lanterns", last: "pink" },
  ocean: { file: "soap", last: "pink" },
  sage: { file: "blossoms", last: "pink" },
};

/** Fill, mark color, and mark: triangle, ring, diamond, square, plus, and star. */
const PLAIN = [
  ["#ec7d38", "#2b2622", "M0-25L24 17H-24z"],
  ["#f7e261", "#2b2622", "M0-22A22 22 0 110 22 22 22 0 010-22zM0-10A10 10 0 100 10 10 10 0 000-10z"],
  ["#7f97f0", "#2b2622", "M0-27L20 0 0 27-20 0z"],
  ["#1f6340", "#fff", "M-18-18H18V18H-18z"],
  ["#8c329f", "#fff", "M-7.5-24h15v16.5h16.5v15H7.5v16.5h-15V7.5H-24v-15h16.5z"],
  ["#8ae8f0", "#2b2622", "M0-28L7.5-9.5 27-8.5 12 4 17 23 0 12.5-17 23-12 4-27-8.5-7.5-9.5z"],
];
const plain = () =>
  `<svg>${PLAIN.map(
    ([fill, ink, mark], i) =>
      `<symbol id="bubble-${i + 1}" viewBox="-50 -50 100 100" overflow="visible"><circle r="46.5" fill="${fill}" style="stroke:color-mix(in srgb,${fill} 66%,var(--bubble-shade));stroke-width:5"/><path d="${mark}" fill="${ink}"/></symbol>`,
  ).join("")}</svg>`;

const current = () => SETS[document.documentElement.dataset.theme as ThemeName] ?? SETS.dalliance;

/** What to call a color out loud, from 1. */
export const colorName = (color: number) => ["", "orange", "yellow", "blue", "green", "purple", art() ? current().last : "cyan"][color];

const art = () => files[`./${current().file}.svg`];

// Out of sight, but not `display: none`, which would take the gradients with it.
const holder = document.createElement("div");
holder.style.cssText = "position:absolute;width:0;height:0;overflow:hidden";
holder.setAttribute("aria-hidden", "true");
document.body.append(holder);
const show = () => (holder.innerHTML = art() ?? plain());
new MutationObserver(show).observe(document.documentElement, { attributeFilter: ["data-theme"] });
show();

/** One bubble, as SVG, `size` across. The inner group is free for animating. */
export const bubble = (color: number, x: number, y: number, size = 1) =>
  color
    ? `<g transform="translate(${x} ${y})"><g class="bubble"><use href="#bubble-${color}" x="${-size / 2}" y="${-size / 2}" width="${size}" height="${size}"/></g></g>`
    : "";
