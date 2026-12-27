// Every game Dally has. The home screen and the routes both come from this list, so a new
// game needs only an entry here. The order doesn't matter: the home screen sorts by name.
import { bubble } from "../bubble-sets";
import { suits } from "../icons";
import { light } from "../lights";
import { face } from "../tiles";
import { mountBridges } from "./bridges";
import { mountCorral } from "./corral";
import { mountGalaxies } from "./galaxies";
import { mountHearts } from "./hearts";
import { mountLightUp } from "./lightup";
import { mountLoopy } from "./loopy";
import { mountMahjong } from "./mahjong";
import { mountMinesweeper } from "./minesweeper";
import { mountRubble } from "./rubble";
import { mountSignpost } from "./signpost";
import { mountSolitaire } from "./solitaire";
import { mountSpades } from "./spades";
import { mountSudoku } from "./sudoku";
import { chevron, mountUnequal } from "./unequal";
import { mountUnruly } from "./unruly";
import { mountWhittle } from "./whittle";
import { mountWindfall } from "./windfall";

/** What the home screen can narrow the games down to, in this order. */
export const CATEGORIES = { arcade: "Arcade", puzzle: "Puzzle", table: "Table" } as const;
export type Category = keyof typeof CATEGORIES;

export interface Game {
  /** Its address (`#/id`), and how a pin is saved, so it can't change later. */
  id: string;
  name: string;
  /** Card, tile, and board games are "table". */
  category: Category;
  /** HTML for the picture on its card. It should size itself in percentages. */
  art: () => string;
  /** Shows the game, and returns what takes it down again. */
  mount: (root: HTMLElement) => () => void;
  /** Being tried out: its address works, but it isn't on the home screen. */
  unlisted?: boolean;
}

const bridgesArt = () => {
  // One bridge, two, and an island that isn't finished yet.
  const islands = [[0, 0, 3], [2, 0, 2], [0, 1.6, 4], [3.4, 1.6, 3]].map(([x, y, n]) => `<circle cx="${x}" cy="${y}" r=".46"/><text x="${x}" y="${y + 0.2}">${n}</text>`);
  return `<svg class="art-bridges" viewBox="-.55 -.55 4.5 2.7" aria-hidden="true"><path d="M0 0H2M-.13 0V1.6M.13 0V1.6M0 1.47H3.4M0 1.73H3.4"/>${islands.join("")}</svg>`;
};

const corralArt = () =>
  // One side is closed off, and a wall is on its way across the rest.
  `<svg class="art-corral" viewBox="0 0 10 7" aria-hidden="true"><defs><pattern id="co-art" width=".9" height=".9" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect class="ground" width=".9" height=".9"/><rect class="line" width=".24" height=".9"/></pattern></defs><rect class="field" width="10" height="7" rx=".4"/><path fill="url(#co-art)" d="M.4 0H3V7H.4A.4 .4 0 0 1 0 6.6V.4A.4 .4 0 0 1 .4 0z"/><path class="wall" d="M3 0h.7v7H3z"/><path class="grow" d="M3.7 4.15H7"/><circle cx="8" cy="1.9" r=".55"/><circle cx="5.3" cy="5.8" r=".55"/></svg>`;

const galaxiesArt = () => {
  // One finished, one partly claimed, and two squares with notes for the dots they could go to.
  const dots = [[1.5, 1, "done"], [4, 0.5, ""], [3.5, 2, ""]].map(([x, y, cls]) => `<circle class="${cls}" cx="${x}" cy="${y}" r=".17"/>`);
  return `<svg class="art-galaxies" viewBox="-.05 -.05 5.1 3.1" aria-hidden="true"><path class="space" d="M0 0H5V3H0z"/><path class="full" d="M0 0H2V1H3V2H1V1H0z"/><path class="claim" d="M3.09 .09H4.91V.91H3.09zM3.09 1.09H3.91V2.91H3.09z"/><path class="grid" d="M0 2H1M1 2V3M2 2V3M3 2V3M3 0V1M4 1V3M4 2H5M4 1H5"/><path class="line" d="M0 1H1V2H3V1M2 0V1H4M0 0H5V3H0z"/><path class="tick" d="M4.4 1.6L4.2 1.7M4.45 1.38L4.38 1.18M4.38 2.45L4.17 2.35M2.62 2.45L2.83 2.35"/>${dots.join("")}</svg>`;
};

const lightUpArt = () => {
  // Two lights in, and a few squares still dark.
  const squares: Record<string, string> = { "#": "wall", "1": "wall", o: "lit bulb", "-": "lit", ".": "" };
  return `<div class="art-lightup">${[..."-o-#1-..o--#--.."].map((k) => `<i class="${squares[k]}">${k === "o" ? light : k === "1" ? k : ""}</i>`).join("")}</div>`;
};

const loopyArt = () => {
  // Three squares by two, with the loop around all but one. One edge is ruled out, and the
  // rest are undecided.
  const dots = [0, 1, 2].flatMap((y) => [0, 1, 2, 3].map((x) => `<circle cx="${x}" cy="${y}" r=".07"/>`));
  const numbers = [[0, 0, 3], [2, 0, 3], [1, 1, 2]].map(([x, y, n]) => `<text x="${x + 0.5}" y="${y + 0.7}">${n}</text>`);
  return `<svg class="art-loopy" viewBox="-.2 -.2 3.4 2.4" aria-hidden="true"><path class="open" d="M0 1H1M2 1H3M1 1V2M2 1V2"/>${dots.join("")}<path class="line" d="M0 0H1V1H2V0H3V2H0Z"/>${numbers.join("")}</svg>`;
};

/** Three tiles in a row, with one on top. */
const mahjongArt = () =>
  `<div class="art-mahjong">${[[0, 0, 0, 34], [1, 0, 0, 13], [2, 0, 0, 40], [0.5, 0, 1, 31]]
    .map(([x, y, z, k], n) => `<i class="mj-tile" style="--x:${x};--y:${y};--z:${z};--l:${1 - z};z-index:${n}">${face(k)}</i>`)
    .join("")}</div>`;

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

/** Four cards to a trick, with the one that matters on top. */
const trickArt = (cards: [string, number][]) =>
  `<div class="art-trick">${cards.map(([rank, suit]) => `<i class="${suit % 2 ? "red" : ""}"><b>${rank}</b>${suits[suit]}</i>`).join("")}</div>`;

const signpostArt = () => {
  // Turns are eighths, clockwise from up.
  const layout: [string, number][] = [["1", 2], ["2", 3], ["", 4], ["", 1], ["", 6], ["3", 4]];
  return `<div class="art-signpost">${layout
    .map(([n, turn]) => `<i class="${n && "number"}"><b>${n}</b><svg viewBox="0 0 24 24" class="${n && n !== "3" ? "used" : ""}"><path transform="rotate(${turn * 45} 12 12) translate(0 ${turn % 2 ? -1.65 : 0})" d="M12 2.5l8 9h-4.7v10H8.7v-10H4z"/></svg></i>`)
    .join("")}</div>`;
};

const rubbleArt = () => {
  // Colors by row, with a few bricks already gone and the ball on its way back.
  const rows = ["11111", "66666", "7..77"];
  const bricks = rows.flatMap((row, r) =>
    [...row].map((k, c) => (k === "." ? "" : `<rect class="p${k}" x="${c + 0.04}" y="${r * 0.6 + 0.04}" width=".92" height=".52" rx=".1"/>`)),
  );
  return `<svg class="art-rubble" viewBox="0 0 5 4.4" aria-hidden="true">${bricks.join("")}<circle cx="2.1" cy="2.5" r=".22"/><rect x="1.9" y="3.9" width="1.7" height=".32" rx=".16"/></svg>`;
};

const unequalArt = () => {
  // Two rows of three, with two squares still empty.
  const at = (v: number) => v * 1.4;
  const squares = ["2", "3", "", "", "1", "4"].map((v, i) => {
    const [x, y] = [at(i % 3), at(Math.floor(i / 3))];
    return `<rect x="${x}" y="${y}" width="1" height="1" rx=".14"/><text x="${x + 0.5}" y="${y + 0.72}">${v}</text>`;
  });
  // Where each one is, in squares, and how far it's turned from "less than".
  const signs = [[0.5, 0, 0], [1.5, 0, 180], [1, 0.5, -90]].map(([x, y, turn]) => `<path transform="translate(${at(x) + 0.5} ${at(y) + 0.5}) rotate(${turn}) scale(.028)" d="${chevron}"/>`);
  return `<svg class="art-unequal" viewBox="-.05 -.05 3.9 2.5" aria-hidden="true">${squares.join("")}${signs.join("")}</svg>`;
};

const unrulyArt = () =>
  // Two colors, with one square still empty.
  `<div class="art-unruly">${[..."1121221211.21221"].map((k) => `<i class="k${k}"></i>`).join("")}</div>`;

const whittleArt = () => {
  // Totals above and to the left, solved but for the last square.
  const row = (total: string, squares: string) => `<b>${total}</b>${squares.split(" ").map((s) => `<i class="wh ${{ x: "out", o: "keep" }[s[1]] ?? ""}"><b>${s[0]}</b></i>`).join("")}`;
  return `<div class="art-whittle"><b></b><b>9</b><b>5</b><b>8</b>${row("7", "4x 5o 2o")}${row("15", "9o 3x 6")}</div>`;
};

const windfallArt = () => {
  // Colors by row, hanging from the top, with one on its way up.
  const rows = [[1, 1, 3, 3, 2], [4, 1, 3, 2], [4, 4, 0, 2, 2]];
  const hung = rows.flatMap((row, r) => row.map((k, c) => bubble(k, c + 0.5 + (r % 2) / 2, r * 0.866 + 0.5)));
  return `<svg class="art-windfall" viewBox="0 0 5 4.4" aria-hidden="true">${hung.join("")}${bubble(3, 2.5, 3.8)}</svg>`;
};

export const GAMES: Game[] = [
  { id: "bridges", name: "Bridges", category: "puzzle", art: bridgesArt, mount: mountBridges },
  { id: "corral", name: "Corral", category: "arcade", art: corralArt, mount: mountCorral },
  { id: "galaxies", name: "Galaxies", category: "puzzle", art: galaxiesArt, mount: mountGalaxies },
  { id: "hearts", name: "Hearts", category: "table", art: () => trickArt([["K", 1], ["7", 1], ["9", 1], ["Q", 0]]), mount: mountHearts },
  { id: "lightup", name: "Light Up", category: "puzzle", art: lightUpArt, mount: mountLightUp },
  { id: "loopy", name: "Loopy", category: "puzzle", art: loopyArt, mount: mountLoopy },
  { id: "mahjong", name: "Mahjong Solitaire", category: "table", art: mahjongArt, mount: mountMahjong },
  { id: "minesweeper", name: "Minesweeper", category: "puzzle", art: minesArt, mount: mountMinesweeper },
  { id: "rubble", name: "Rubble", category: "arcade", art: rubbleArt, mount: mountRubble },
  { id: "signpost", name: "Signpost", category: "puzzle", art: signpostArt, mount: mountSignpost },
  { id: "solitaire", name: "Solitaire", category: "table", art: cardsArt, mount: mountSolitaire },
  { id: "spades", name: "Spades", category: "table", art: () => trickArt([["A", 3], ["K", 3], ["10", 3], ["2", 0]]), mount: mountSpades },
  { id: "sudoku", name: "Sudoku", category: "puzzle", art: sudokuArt, mount: mountSudoku },
  { id: "unequal", name: "Unequal", category: "puzzle", art: unequalArt, mount: mountUnequal },
  { id: "unruly", name: "Unruly", category: "puzzle", art: unrulyArt, mount: mountUnruly },
  { id: "whittle", name: "Whittle", category: "puzzle", art: whittleArt, mount: mountWhittle },
  { id: "windfall", name: "Windfall", category: "arcade", art: windfallArt, mount: mountWindfall },
];
