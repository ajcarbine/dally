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

export function renderHome(root: HTMLElement) {
  root.innerHTML = `
    <main class="screen home">
      <header>
        <div class="wordmark"><img src="/icon.svg" alt="" />Dally</div>
        <p class="tagline">Small games, done well.</p>
      </header>
      <section class="shelf" aria-label="Games">
        <button class="game-card" data-go="minesweeper">
          <div class="art">${minesArt()}</div>
          <div><h2>Minesweeper</h2><p>Every board solvable by logic alone.</p></div>
        </button>
        <button class="game-card" disabled>
          <span class="badge">Soon</span>
          <div class="art">${sudokuArt()}</div>
          <div><h2>Sudoku</h2><p>Hand-graded difficulty.</p></div>
        </button>
        <button class="game-card" disabled>
          <span class="badge">Soon</span>
          <div class="art">${cardsArt()}</div>
          <div><h2>Solitaire</h2><p>Klondike, FreeCell and friends.</p></div>
        </button>
      </section>
      <footer>Minesweeper generation uses Simon Tatham's no-guess algorithm from his Portable Puzzle Collection (MIT).</footer>
    </main>`;
  root.querySelectorAll<HTMLButtonElement>("[data-go]").forEach((b) =>
    b.addEventListener("click", () => (location.hash = `#/${b.dataset.go}`)),
  );
}
