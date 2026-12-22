// Every game Dally has. The home screen and the routes both come from this list, so a new
// game needs only an entry here. The order doesn't matter: the home screen sorts by name.
import { bubble } from "../bubble-sets";
import { mountMinesweeper } from "./minesweeper";
import { mountSignpost } from "./signpost";
import { mountSolitaire } from "./solitaire";
import { mountSudoku } from "./sudoku";
import { mountWindfall } from "./windfall";

export interface Game {
  /** Its address (`#/id`), and how a pin is saved, so it can't change later. */
  id: string;
  name: string;
  /** Shown on wider screens only. */
  about: string;
  /** HTML for the picture on its card. It should size itself in percentages. */
  art: () => string;
  /** Shows the game, and returns what takes it down again. */
  mount: (root: HTMLElement) => () => void;
  /** Being tried out: its address works, but it isn't on the home screen. */
  unlisted?: boolean;
}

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

const windfallArt = () => {
  // Colors by row, hanging from the top, with one on its way up.
  const rows = [[1, 1, 3, 3, 2], [4, 1, 3, 2], [4, 4, 0, 2, 2]];
  const hung = rows.flatMap((row, r) => row.map((k, c) => bubble(k, c + 0.5 + (r % 2) / 2, r * 0.866 + 0.5)));
  return `<svg class="art-windfall" viewBox="0 0 5 4.4" aria-hidden="true">${hung.join("")}${bubble(3, 2.5, 3.8)}</svg>`;
};

export const GAMES: Game[] = [
  { id: "minesweeper", name: "Minesweeper", about: "Every board solvable by logic alone.", art: minesArt, mount: mountMinesweeper },
  { id: "signpost", name: "Signpost", about: "Follow the arrows to link every square.", art: signpostArt, mount: mountSignpost },
  { id: "solitaire", name: "Solitaire", about: "Klondike and FreeCell. Every deal can be won.", art: cardsArt, mount: mountSolitaire },
  { id: "sudoku", name: "Sudoku", about: "Graded by the logic each puzzle needs.", art: sudokuArt, mount: mountSudoku },
  { id: "windfall", name: "Windfall", about: "Aim, match three, and bring down the rest.", art: windfallArt, mount: mountWindfall, unlisted: true },
];
