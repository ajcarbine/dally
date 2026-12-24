// The Appearance sheet, and the ball in the theme's colors that opens it. There's one sheet
// for the whole app, outside the screens. A screen only has to put `appearanceButton` last in
// its top bar, and a game that moves on its own has to pause when it's clicked.
import { icons } from "./icons";
import { appearance, MODES, setAppearance, swatchStyle, THEMES, type Mode, type ThemeName } from "./theme";

export const appearanceButton = `<button class="btn ghost theme-ball" data-appearance aria-label="Appearance" aria-haspopup="dialog" title="Appearance"><i></i></button>`;

const sheetHtml = `
  <div class="options-sheet appearance">
    <header><h2>Appearance</h2><button class="btn ghost" data-close aria-label="Close">${icons.close}</button></header>
    <div class="swatches" role="group" aria-label="Theme">${(Object.keys(THEMES) as ThemeName[])
      .map((t) => `<button class="swatch" data-theme-pick="${t}" title="${THEMES[t].label}" aria-label="${THEMES[t].label}" style="${swatchStyle(t)}"></button>`)
      .join("")}<span class="theme-name"></span></div>
    <div class="segmented" role="group" aria-label="Light or dark">${(Object.keys(MODES) as Mode[])
      .map((m) => `<button data-mode-pick="${m}">${MODES[m]}</button>`)
      .join("")}</div>
  </div>`;

export function initAppearance() {
  const dialog = document.createElement("dialog");
  dialog.className = "options";
  dialog.setAttribute("aria-label", "Appearance");
  dialog.innerHTML = sheetHtml;
  document.body.append(dialog);

  const sync = () => {
    const { theme, mode } = appearance();
    dialog.querySelectorAll<HTMLElement>("[data-theme-pick]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.themePick === theme)));
    dialog.querySelectorAll<HTMLElement>("[data-mode-pick]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.modePick === mode)));
    dialog.querySelector(".theme-name")!.textContent = THEMES[theme].label;
  };
  sync();

  dialog.addEventListener("click", (e) => {
    const target = e.target as Element;
    // The dialog itself is only hit on its backdrop.
    if (target === dialog || target.closest("[data-close]")) return dialog.close();
    const pick = target.closest<HTMLElement>("[data-theme-pick], [data-mode-pick]");
    if (!pick) return;
    const { themePick, modePick } = pick.dataset;
    setAppearance(themePick ? { theme: themePick as ThemeName } : { mode: modePick as Mode });
    sync();
  });

  const onBall = (e: Event) => (e.target as Element).closest?.("[data-appearance]");
  document.addEventListener("click", (e) => onBall(e) && dialog.showModal());
  // Clicking the ball shouldn't take focus: Space would then press it again.
  document.addEventListener("mousedown", (e) => onBall(e) && e.preventDefault());

  // The games listen for their shortcuts on the document, which this gets to first.
  window.addEventListener("keydown", (e) => dialog.open && e.stopPropagation(), true);
  // Going back leaves the screen it was opened on.
  window.addEventListener("hashchange", () => dialog.close());
}
