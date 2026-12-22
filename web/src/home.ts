import { bindUpdate, updateHtml } from "./update";
import { appearance, MODES, setAppearance, THEMES, type Mode, type ThemeName } from "./theme";

const minesArt = () => {
  // A tiny frozen game: opened area with numbers, glazed tiles around it.
  const layout = [
    "hhhhhh",
    "h12hhh",
    "h1o1hh",
    "hoo11h",
  ];
  const nums: Record<string, number> = { "1": 1, "2": 2 };
  return `<div class="art-mines">${layout
    .join("")
    .split("")
    .map((c) =>
      c === "h"
        ? "<i></i>"
        : c === "o"
          ? `<i class="o"></i>`
          : `<i class="o"><b class="n${nums[c]}">${c}</b></i>`,
    )
    .join("")}</div>`;
};

const sudokuArt = () =>
  `<div class="art-sudoku">${[5, "", 3, "", 7, "", 1, "", 9].map((n) => `<i>${n}</i>`).join("")}</div>`;

const cardsArt = () =>
  `<div class="art-cards"><i style="left:4%;transform:rotate(-10deg)">A</i><i style="left:30%;color:var(--danger)">♥</i><i style="left:56%;transform:rotate(10deg)">K</i></div>`;

const signpostArt = () => {
  // Turns are eighths, clockwise from up.
  const layout: [string, number][] = [["1", 2], ["2", 3], ["", 4], ["", 1], ["", 6], ["3", 4]];
  return `<div class="art-signpost">${layout
    .map(([n, turn]) => `<i><b>${n}</b><svg viewBox="0 0 24 24" class="${n && n !== "3" ? "used" : ""}"><path transform="rotate(${turn * 45} 12 12) translate(0 ${turn % 2 ? -1.65 : 0})" d="M12 2.5l8 9h-4.7v10H8.7v-10H4z"/></svg></i>`)
    .join("")}</div>`;
};

export function renderHome(root: HTMLElement) {
  root.innerHTML = `
    <main class="screen home">
      <header>
        <div class="wordmark"><img src="/icon.svg" alt="" />Dally</div>
        ${updateHtml}
      </header>
      <section class="shelf" aria-label="Games">
        <button class="game-card" data-go="minesweeper">
          <div class="art">${minesArt()}</div>
          <div><h2>Minesweeper</h2><p>Every board solvable by logic alone.</p></div>
        </button>
        <button class="game-card" data-go="sudoku">
          <div class="art">${sudokuArt()}</div>
          <div><h2>Sudoku</h2><p>Graded by the logic each puzzle needs.</p></div>
        </button>
        <button class="game-card" data-go="solitaire">
          <div class="art">${cardsArt()}</div>
          <div><h2>Solitaire</h2><p>Klondike and FreeCell. Every deal can be won.</p></div>
        </button>
        <button class="game-card" data-go="signpost">
          <div class="art">${signpostArt()}</div>
          <div><h2>Signpost</h2><p>Follow the arrows to link every square.</p></div>
        </button>
      </section>
      <section class="appearance" aria-label="Appearance">
        <div class="swatches" role="group" aria-label="Theme">${(Object.keys(THEMES) as ThemeName[])
          .map(
            (t) =>
              `<button class="swatch" data-theme-pick="${t}" title="${THEMES[t].label}" aria-label="${THEMES[t].label}" style="--a:${THEMES[t].swatch[0]};--b:${THEMES[t].swatch[1]}"></button>`,
          )
          .join("")}<span class="theme-name"></span></div>
        <div class="segmented" role="group" aria-label="Light or dark">${(Object.keys(MODES) as Mode[])
          .map((m) => `<button data-mode-pick="${m}">${MODES[m]}</button>`)
          .join("")}</div>
      </section>
      <footer>Minesweeper and Signpost use Simon Tatham's puzzle generators from his Portable Puzzle Collection (MIT). <a href="#/licenses">Licenses</a></footer>
    </main>`;
  const syncAppearance = () => {
    const { theme, mode } = appearance();
    root.querySelectorAll<HTMLButtonElement>("[data-theme-pick]").forEach((b) =>
      b.setAttribute("aria-pressed", String(b.dataset.themePick === theme)),
    );
    root.querySelectorAll<HTMLButtonElement>("[data-mode-pick]").forEach((b) =>
      b.setAttribute("aria-pressed", String(b.dataset.modePick === mode)),
    );
    root.querySelector(".theme-name")!.textContent = THEMES[theme].label;
  };
  root.querySelectorAll<HTMLButtonElement>("[data-theme-pick]").forEach((b) =>
    b.addEventListener("click", () => {
      setAppearance({ theme: b.dataset.themePick as ThemeName });
      syncAppearance();
    }),
  );
  root.querySelectorAll<HTMLButtonElement>("[data-mode-pick]").forEach((b) =>
    b.addEventListener("click", () => {
      setAppearance({ mode: b.dataset.modePick as Mode });
      syncAppearance();
    }),
  );
  syncAppearance();
  bindUpdate(root);
  root.querySelectorAll<HTMLButtonElement>("[data-go]").forEach((b) =>
    b.addEventListener("click", () => (location.hash = `#/${b.dataset.go}`)),
  );
}
