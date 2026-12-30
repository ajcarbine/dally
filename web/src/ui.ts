// Pieces that more than one game screen uses.
import { icons } from "./icons";

export function store(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Private window or blocked storage: play on, it just isn't remembered.
  }
}

/* ---------- Message strip ---------- */
export interface Action {
  label: string;
  run: () => void;
  /** Shown as a cross: it only takes the message away. */
  dismiss?: boolean;
}

export const messageHtml = `<div class="message"><p role="status"></p><div class="message-actions"></div></div>`;

/**
 * Returns a function that shows a message, with buttons for what can be done about it.
 * Its `dismiss` takes the message away if that's one of them, and says whether it did.
 */
export function messageStrip(root: HTMLElement) {
  const text = root.querySelector<HTMLElement>(".message p")!;
  const buttons = root.querySelector<HTMLElement>(".message-actions")!;
  let cross: Action | undefined;
  const say = (message: string, ...actions: Action[]) => {
    cross = actions.find((a) => a.dismiss);
    text.textContent = message;
    buttons.replaceChildren(
      ...actions.map(({ label, run, dismiss }) => {
        const b = document.createElement("button");
        b.className = dismiss ? "btn ghost" : "btn";
        if (dismiss) {
          b.innerHTML = icons.close;
          b.title = `${label} (Esc)`;
          b.setAttribute("aria-label", label);
        } else {
          b.textContent = label;
        }
        b.addEventListener("click", run);
        return b;
      }),
    );
  };
  const dismiss = () => {
    const shown = cross;
    shown?.run();
    return shown !== undefined;
  };
  return Object.assign(say, { dismiss });
}

/* ---------- Winning ---------- */
const RIPPLE_MS = 550;

/**
 * Time a ripple across a board from the square at `from`, the last one played. It takes as
 * long on every size. Each cell's share is `--d`, and the styles for `.solved` do the rest.
 */
export function ripple(cells: HTMLElement[], width: number, from: number) {
  stagger(cells, cells.map((_, i) => Math.hypot((i % width) - (from % width), Math.floor(i / width) - Math.floor(from / width))));
}

/** The same for cells of any shape, given how far away each one is. */
export function stagger(cells: (HTMLElement | SVGElement)[], away: number[]) {
  const farthest = Math.max(...away);
  cells.forEach((c, i) => c.style.setProperty("--d", `${Math.round((away[i] / farthest) * RIPPLE_MS)}ms`));
}

/* ---------- Options ---------- */
type Specs<K extends string> = Record<K, { label: string; on: boolean }>;

export function loadOptions<K extends string>(key: string, specs: Specs<K>): Record<K, boolean> {
  const names = Object.keys(specs) as K[];
  const opts = Object.fromEntries(names.map((k) => [k, specs[k].on])) as Record<K, boolean>;
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "{}");
    for (const k of names) if (typeof saved[k] === "boolean") opts[k] = saved[k];
  } catch {
    // Unreadable options: the defaults are fine.
  }
  return opts;
}

/**
 * `actions` is the HTML for the buttons at the top, and `more` for anything under the switches.
 * `keys` lists the keyboard shortcuts.
 */
export const optionsHtml = <K extends string>(specs: Specs<K>, actions: string, keys: string[][], more = "") => `
  <dialog class="options" aria-label="Options">
    <div class="options-sheet">
      <header><h2>Options</h2><button class="btn ghost" data-act="close" aria-label="Close">${icons.close}</button></header>
      <div class="options-row">${actions}</div>
      ${(Object.keys(specs) as K[])
        .map((k) => `<label><span>${specs[k].label}</span><input type="checkbox" role="switch" data-option="${k}" /></label>`)
        .join("")}
      ${more}
      <dl>${keys.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join("")}</dl>
    </div>
  </dialog>`;

/** Keep the switches, `options`, and its saved copy in step. Returns a way to set one without calling `changed`. */
export function bindOptions<K extends string>(
  dialog: HTMLElement,
  key: string,
  options: Record<K, boolean>,
  changed: (name: K) => void,
) {
  const set = (name: K, on: boolean) => {
    if (options[name] === on) return;
    options[name] = on;
    store(key, JSON.stringify(options));
    const box = dialog.querySelector<HTMLInputElement>(`[data-option="${name}"]`);
    if (box) box.checked = on;
  };
  dialog.querySelectorAll<HTMLInputElement>("[data-option]").forEach((box) => {
    const name = box.dataset.option as K;
    box.checked = options[name];
    box.addEventListener("change", () => {
      set(name, box.checked);
      changed(name);
    });
  });
  return set;
}
