// The light in Light Up, one for each theme. The page holds one at a time, as an SVG symbol with
// the id `light`, and swaps it when the theme changes.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A theme whose file is missing gets the plain bulb below.
import { themedSymbols } from "../theme";

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

const PLAIN = `<svg><symbol id="light" viewBox="0 0 24 24"><g fill="none" stroke="#1d1713" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 1.8a7.2 7.2 0 00-4.3 13c.8.6 1.3 1.5 1.3 2.6h6c0-1.1.5-2 1.3-2.6A7.2 7.2 0 0012 1.8z" fill="#fff"/><path d="M9.4 20.2h5.2M10.7 22.6h2.6"/></g></symbol></svg>`;

themedSymbols((theme) => files[`./${theme}.svg`] ?? PLAIN);

/** The current theme's light, which fills whatever it's in. */
export const light = `<svg viewBox="0 0 100 100" aria-hidden="true"><use href="#light" width="100" height="100"/></svg>`;
