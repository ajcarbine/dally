// Color theme and light/dark mode, carried over from Revere's theme kit. The palettes live
// in themes/*.css, keyed by `data-theme` and `data-mode` on <html>. The choice is per device,
// so localStorage holds it. If storage is blocked the defaults apply.

export const THEMES = {
  dalliance: { label: "Dalliance", swatch: ["#8b7355", "#a4927a"] },
  amethyst: { label: "Amethyst", swatch: ["#7c6680", "#8e7892"] },
  ember: { label: "Ember", swatch: ["#a0522d", "#ff7f50"] },
  ocean: { label: "Ocean", swatch: ["#0284c7", "#0ea5e9"] },
  sage: { label: "Sage", swatch: ["#6b7c66", "#7d8e78"] },
} as const;

export type ThemeName = keyof typeof THEMES;
export type Mode = "system" | "light" | "dark";
export const MODES: Record<Mode, string> = { system: "Auto", light: "Light", dark: "Dark" };

/** The colors of the ball that stands for a theme, for its `style`. */
export const swatchStyle = (theme: ThemeName) => `--ball-a:${THEMES[theme].swatch[0]};--ball-b:${THEMES[theme].swatch[1]}`;

export interface Appearance {
  theme: ThemeName;
  mode: Mode;
}

const KEY = "dally.appearance";
const DEFAULT: Appearance = { theme: "dalliance", mode: "system" };

const darkQuery = matchMedia("(prefers-color-scheme: dark)");
let current = load();

function load(): Appearance {
  try {
    const v = { ...DEFAULT, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
    if (!(v.theme in THEMES)) v.theme = DEFAULT.theme;
    if (!(v.mode in MODES)) v.mode = DEFAULT.mode;
    return v;
  } catch {
    return { ...DEFAULT };
  }
}

function apply() {
  const root = document.documentElement;
  const dark = current.mode === "dark" || (current.mode === "system" && darkQuery.matches);
  root.dataset.theme = current.theme;
  root.dataset.mode = dark ? "dark" : "light";
  root.style.colorScheme = dark ? "dark" : "light";
  // The ball in the top bar. The ones in the Appearance sheet set their own.
  const [a, b] = THEMES[current.theme].swatch;
  root.style.setProperty("--ball-a", a);
  root.style.setProperty("--ball-b", b);
  // Match the browser/OS chrome to the page background.
  const bg = getComputedStyle(root).getPropertyValue("--bg").trim();
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (meta && bg) meta.content = bg;
}

export function appearance(): Appearance {
  return current;
}

export function setAppearance(patch: Partial<Appearance>) {
  current = { ...current, ...patch };
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // Private window or blocked storage: the choice still applies, it just isn't remembered.
  }
  apply();
}

/**
 * Artwork that goes with the theme, as SVG symbols for `<use>` to refer to by id. `draw` gives
 * the current theme's, and runs again whenever the theme changes.
 */
export function themedSymbols(draw: (theme: ThemeName) => string) {
  // Out of sight, but not `display: none`, which would take the gradients with it.
  const holder = document.createElement("div");
  holder.style.cssText = "position:absolute;width:0;height:0;overflow:hidden";
  holder.setAttribute("aria-hidden", "true");
  document.body.append(holder);
  const show = () => (holder.innerHTML = draw((document.documentElement.dataset.theme as ThemeName) ?? DEFAULT.theme));
  new MutationObserver(show).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  show();
}

/** Apply the saved appearance and keep "Auto" in step with the system setting. */
export function initTheme() {
  apply();
  darkQuery.addEventListener("change", () => current.mode === "system" && apply());
}
