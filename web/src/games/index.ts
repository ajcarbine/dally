// Every game Dally has. The home screen and the routes both come from this list, so a new
// game needs only an entry here. The order doesn't matter: the home screen sorts by name.
import { block, MAIN } from "../blocks";
import { bubble } from "../bubble-sets";
import { stillCritter } from "../bubble-sets/critters";
import { cardElement } from "../cards";
import { suits } from "../icons";
import { light } from "../lights";
import { KINDS, hollow, slab, stone } from "../stones";
import { face } from "../tiles";
import { mountBridges } from "./bridges";
import { mountCorral } from "./corral";
import { mountGalaxies } from "./galaxies";
import { mountHearts } from "./hearts";
import { mountLightUp } from "./lightup";
import { mountLoopy } from "./loopy";
import { mountMahjong } from "./mahjong";
import { mountMancala } from "./mancala";
import { mountMinesweeper } from "./minesweeper";
import { flipperPath, mountPinball } from "./pinball";
import { mountRubble } from "./rubble";
import { mountShimmy } from "./shimmy";
import { arrow, mountSignpost, star } from "./signpost";
import { mountSolitaire } from "./solitaire";
import { mountSpades } from "./spades";
import { mountSudoku } from "./sudoku";
import { mountTumble, tumbleCritters } from "./tumble";
import { chevron, mountUnequal } from "./unequal";
import { mountUnruly } from "./unruly";
import { mountWhittle } from "./whittle";
import { mountWindfall, windfallCritters } from "./windfall";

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
  /** Still being worked on: its address works, but it's on the home screen only when beta games are. */
  beta?: boolean;
}

// The pictures are small games that could really come up. Each puzzle has one solution, and shows
// only marks that lead to it, drawn as its own screen would.

const bridgesArt = () => {
  // One bridge is left to draw, down the right side.
  const islands = [[0, 0, 3], [3, 0, 2], [0, 2, 4], [3, 2, 3]].map(
    ([x, y, n]) => `<g class="${x ? "" : "done"}"><circle cx="${x}" cy="${y}" r=".46"/><text x="${x}" y="${y + 0.2}">${n}</text></g>`,
  );
  return `<svg class="art-bridges" viewBox="-.55 -.55 4.1 3.1" aria-hidden="true"><path d="M0 0H3M-.13 0V2M.13 0V2M0 1.87H3M0 2.13H3"/>${islands.join("")}</svg>`;
};

const corralArt = () =>
  // One side is closed off. Across the rest, a wall has reached it at one end, and is still
  // growing at the other. A cell is 1 across, and a ball is just narrower.
  `<svg class="art-corral" viewBox="0 0 12 8" aria-hidden="true"><defs><pattern id="co-art" width=".9" height=".9" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect class="ground" width=".9" height=".9"/><rect class="line" width=".24" height=".9"/></pattern></defs><rect class="field" width="12" height="8" rx=".4"/><path fill="url(#co-art)" d="M.4 0H3V8H.4A.4 .4 0 0 1 0 7.6V.4A.4 .4 0 0 1 .4 0z"/><path class="wall" d="M3 0h1v4h2v1H4v3H3z"/><path class="grow" d="M6 4.5H8.5"/><path d="M8.5 4l1 .5-1 .5z"/><circle cx="9.7" cy="1.9" r=".45"/><circle cx="6.6" cy="6.5" r=".45"/></svg>`;

const galaxiesArt = () => {
  // Two are finished. The big one has its middle row, and notes for the rest of its squares.
  const dots = [[1.5, 1.5, "done"], [0.5, 2, "done"], [3.5, 1.5, ""], [4.5, 0.5, ""]].map(([x, y, cls]) => `<circle class="${cls}" cx="${x}" cy="${y}" r=".17"/>`);
  return `<svg class="art-galaxies" viewBox="-.05 -.05 5.1 3.1" aria-hidden="true"><path class="space" d="M0 0H5V3H0z"/><path class="full" d="M0 0H2V2H3V3H0z"/><rect class="claim" x="2.09" y="1.09" width="2.82" height=".82" rx=".16"/><path class="grid" d="M3 0V1M4 0V1M2 1H5M3 2H5M4 2V3"/><path class="line" d="M0 1H1V3M2 0V2H3V3M0 0H5V3H0z"/><path class="tick" d="M2.58 .58L2.77 .77M3.5 .62V.88M3.5 2.38V2.12M4.42 2.42L4.23 2.23"/>${dots.join("")}</svg>`;
};

const lightUpArt = () => {
  // Two lights in, and two to go: one more beside the 3, and one beside the 1.
  const squares: Record<string, string> = { "#": "wall", 1: "wall", 3: "wall", o: "lit bulb", "-": "lit", ".": "" };
  return `<div class="art-lightup">${[..."..-#1--o--o3#.-."].map((k) => `<i class="${squares[k]}">${k === "o" ? light : k > "0" && k < "9" ? k : ""}</i>`).join("")}</div>`;
};

const loopyArt = () => {
  // Three squares by two, with the loop going around all but the top middle one. Two edges are
  // ruled out, and the right and bottom are still undecided.
  const dots = [0, 1, 2].flatMap((y) => [0, 1, 2, 3].map((x) => `<circle cx="${x}" cy="${y}" r=".07"/>`));
  const numbers = [[0, 0, 3], [2, 0, 3], [1, 1, 2]].map(([x, y, n]) => `<text class="${x ? "" : "done"}" x="${x + 0.5}" y="${y + 0.7}">${n}</text>`);
  return `<svg class="art-loopy" viewBox="-.2 -.2 3.4 2.4" aria-hidden="true"><path class="open" d="M3 0V2M0 2H3M2 1H3M1 1V2M2 1V2"/>${dots.join("")}<path class="line" d="M0 2V0H1V1H2V0H3"/>${numbers.join("")}</svg>`;
};

/** Three tiles in a row, with one on top. */
const mahjongArt = () =>
  `<div class="art-mahjong">${[[0, 0, 0, 34], [1, 0, 0, 13], [2, 0, 0, 40], [0.5, 0, 1, 31]]
    .map(([x, y, z, k], n) => `<i class="mj-tile" style="--x:${x};--y:${y};--z:${z};--l:${1 - z};z-index:${n}">${face(k)}</i>`)
    .join("")}</div>`;

const mancalaArt = () => {
  // After the usual first move: the third pit, which ends in the store.
  const rows = [[4, 4, 4, 4, 4, 4], [4, 4, 0, 5, 5, 5]];
  let n = 0;
  const pile = (x: number, y: number, count: number) =>
    Array.from({ length: count }, (_, i) => stone(n++ % KINDS, [x + Math.cos(i * 2.4) * 0.2 * Math.sqrt(i + 0.3), y + Math.sin(i * 2.4) * 0.2 * Math.sqrt(i + 0.3), 0.42]));
  const pits = rows.flatMap((row, y) => row.map((count, x) => `<i style="--x:${x + 1}; --y:${y}">${hollow}</i>`));
  const stones = rows.flatMap((row, y) => row.map((count, x) => pile(x + 1.7, y + 0.7, count).join("")));
  return `<div class="art-mancala">${slab(false)}<i class="store" style="--x:0">${hollow}</i>${pits.join("")}<i class="store" style="--x:7">${hollow}</i><svg viewBox="0 0 8.4 2.4">${stones.join("")}${pile(7.7, 1.2, 1).join("")}</svg></div>`;
};

const minesArt = () => {
  // What one tap opened: blank squares out to the numbers around them. There are five mines.
  const layout = ["   1hh", "11 2hh", "h223hh", "hhhhhh"];
  return `<div class="art-mines">${[...layout.join("")]
    .map((c) => (c === "h" ? "<i></i>" : `<i class="o">${c === " " ? "" : `<b class="n${c}">${c}</b>`}</i>`))
    .join("")}</div>`;
};

const sudokuArt = () =>
  `<div class="art-sudoku">${[5, "", 3, "", 7, "", 1, "", 9].map((n) => `<i>${n}</i>`).join("")}</div>`;

const cardsArt = () => {
  // The first columns of Klondike, where the 8 and 7 can go on the 9. -1 is face down.
  const columns = [[38, 50], [-1, 7, 19], [-1, -1, 47]];
  const cards = columns.flatMap((column, x) => {
    let y = 0;
    return column.map((c) => {
      const el = cardElement(Math.max(c, 0));
      el.classList.toggle("down", c < 0);
      el.style.cssText = `--x:${x};--y:${y}`;
      y += c < 0 ? 0.14 : 0.52;
      return el.outerHTML;
    });
  });
  return `<div class="art-cards">${cards.join("")}</div>`;
};

/** Four cards to a trick, with the one that matters on top. */
const trickArt = (cards: [string, number][]) =>
  `<div class="art-trick">${cards.map(([rank, suit]) => `<i class="${suit % 2 ? "red" : ""}"><b>${rank}</b>${suits[suit]}</i>`).join("")}</div>`;

const shimmyArt = () => {
  // A small tray, with the main block at the far corner from the opening. It's the only one drawn
  // as it is in the game, so that it stands out here too.
  const plain = [[0, 0, 2, 1], [1, 1, 1, 1], [0, 2, 1, 1], [1, 2, 1, 1], [2, 2, 1, 2], [3, 2, 1, 1], [1, 3, 1, 1]];
  const blocks = plain.map(([x, y, w, h]) => `<rect x="${x + 0.05}" y="${y + 0.05}" width="${w - 0.1}" height="${h - 0.1}" rx=".12"/>`);
  return `<svg class="art-shimmy" viewBox="-.2 -.2 4.4 4.4" aria-hidden="true"><path class="wall" d="M-.12 4.12V.08A.2 .2 0 0 1 .08 -.12H3.92A.2 .2 0 0 1 4.12 .08V3.92A.2 .2 0 0 1 3.92 4.12H2.05"/>${blocks.join("")}${block(MAIN, [2, 0])}</svg>`;
};

const signpostArt = () => {
  // 1 to 3 are linked, and the other three squares have nothing leading to them yet. Turns are
  // eighths, clockwise from up, and the last square has none.
  const layout: [number, number?][] = [[1, 4], [0, 3], [0, 6], [2, 2], [3, 1], [6]];
  return `<div class="art-signpost">${layout
    .map(([n, turn]) => {
      const used = n === 1 || n === 2;
      const loose = n === 0 || n === 6;
      return `<i class="${n ? "number" : ""}${used ? " done" : ""}"><b>${n || ""}</b>${turn === undefined ? star : arrow(turn, used)}${loose ? `<u class="dot"></u>` : ""}</i>`;
    })
    .join("")}</div>`;
};

const pinballArt = () => {
  // The bottom of the table, with the left flipper up and the ball on its way.
  const flipper = (x: number, turn: number, way: number) => `<path class="live" transform="translate(${x} 15.5) scale(${way} 1) rotate(${turn})" d="${flipperPath}"/>`;
  return `<svg class="art-pinball" viewBox=".5 11.5 8.2 5.2" aria-hidden="true"><path class="wall" d="M.8 12.5V14.27L2.5 15.174M8.4 12.5V14.27L6.7 15.174"/><path class="sling" d="M1.75 12.2L2.95 14.2L1.75 13.55zM7.45 12.2L6.25 14.2L7.45 13.55z"/>${flipper(2.65, -27, 1)}${flipper(6.65, 28, -1)}<circle cx="4.75" cy="12.7" r=".3"/></svg>`;
};

const rubbleArt = () => {
  // Colors by row, with a few bricks already gone and the ball on its way back.
  const rows = ["11111", "66666", "7..77"];
  const bricks = rows.flatMap((row, r) =>
    [...row].map((k, c) => (k === "." ? "" : `<rect class="p${k}" x="${c + 0.04}" y="${r * 0.6 + 0.04}" width=".92" height=".52" rx=".1"/>`)),
  );
  return `<svg class="art-rubble" viewBox="0 0 5 4.4" aria-hidden="true">${bricks.join("")}<circle cx="2.1" cy="2.5" r=".22"/><rect x="1.9" y="3.9" width="1.7" height=".32" rx=".16"/></svg>`;
};

const tumbleArt = () => {
  // One swap from a line: the blue at the top goes down a square.
  const piece = tumbleCritters() ? stillCritter : bubble;
  const columns = [[2, 3], [1, 2, 3], [4, 3], [1, 4]];
  const tiles = columns.flatMap((column, x) => column.map((k, y) => piece(k, x + 0.5, 2.5 - y, 0.9)));
  return `<svg class="art-tumble" viewBox="0 0 4 3" aria-hidden="true">${tiles.join("")}</svg>`;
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
  // Two colors, with three squares still empty.
  `<div class="art-unruly">${[..."122.21211..22112"].map((k) => `<i class="k${k}"></i>`).join("")}</div>`;

const whittleArt = () => {
  // Solved but for the last square, which has to go.
  const total = (n: number, done: boolean) => `<b class="${done ? "done" : ""}">${n}</b>`;
  const row = (squares: string) => squares.split(" ").map((s) => `<i class="wh ${{ x: "out", o: "keep" }[s[1]] ?? ""}"><b>${s[0]}</b></i>`).join("");
  return `<div class="art-whittle"><b></b>${total(9, true)}${total(5, true)}${total(2, false)}${total(7, true)}${row("4x 5o 2o")}${total(9, false)}${row("9o 3x 6")}</div>`;
};

const windfallArt = () => {
  // Colors by row, hanging from the top, with one on its way up.
  const piece = windfallCritters() ? stillCritter : bubble;
  const rows = [[1, 1, 3, 3, 2], [4, 1, 3, 2], [4, 4, 0, 2, 2]];
  const hung = rows.flatMap((row, r) => row.map((k, c) => piece(k, c + 0.5 + (r % 2) / 2, r * 0.866 + 0.5)));
  return `<svg class="art-windfall" viewBox="0 0 5 4.4" aria-hidden="true">${hung.join("")}${piece(3, 2.5, 3.8)}</svg>`;
};

export const GAMES: Game[] = [
  { id: "bridges", name: "Bridges", category: "puzzle", art: bridgesArt, mount: mountBridges },
  { id: "corral", name: "Corral", category: "arcade", art: corralArt, mount: mountCorral },
  { id: "galaxies", name: "Galaxies", category: "puzzle", art: galaxiesArt, mount: mountGalaxies },
  { id: "hearts", name: "Hearts", category: "table", art: () => trickArt([["K", 1], ["7", 1], ["9", 1], ["Q", 0]]), mount: mountHearts },
  { id: "lightup", name: "Light Up", category: "puzzle", art: lightUpArt, mount: mountLightUp },
  { id: "loopy", name: "Loopy", category: "puzzle", art: loopyArt, mount: mountLoopy },
  { id: "mahjong", name: "Mahjong Solitaire", category: "table", art: mahjongArt, mount: mountMahjong },
  { id: "mancala", name: "Mancala", category: "table", art: mancalaArt, mount: mountMancala, beta: true },
  { id: "minesweeper", name: "Minesweeper", category: "puzzle", art: minesArt, mount: mountMinesweeper },
  { id: "pinball", name: "Pinball", category: "arcade", art: pinballArt, mount: mountPinball, beta: true },
  { id: "rubble", name: "Rubble", category: "arcade", art: rubbleArt, mount: mountRubble },
  { id: "shimmy", name: "Shimmy", category: "puzzle", art: shimmyArt, mount: mountShimmy },
  { id: "signpost", name: "Signpost", category: "puzzle", art: signpostArt, mount: mountSignpost },
  { id: "solitaire", name: "Solitaire", category: "table", art: cardsArt, mount: mountSolitaire },
  { id: "spades", name: "Spades", category: "table", art: () => trickArt([["A", 3], ["5", 3], ["9", 3], ["2", 0]]), mount: mountSpades },
  { id: "sudoku", name: "Sudoku", category: "puzzle", art: sudokuArt, mount: mountSudoku },
  { id: "tumble", name: "Tumble", category: "arcade", art: tumbleArt, mount: mountTumble },
  { id: "unequal", name: "Unequal", category: "puzzle", art: unequalArt, mount: mountUnequal },
  { id: "unruly", name: "Unruly", category: "puzzle", art: unrulyArt, mount: mountUnruly },
  { id: "whittle", name: "Whittle", category: "puzzle", art: whittleArt, mount: mountWhittle },
  { id: "windfall", name: "Windfall", category: "arcade", art: windfallArt, mount: mountWindfall },
];
