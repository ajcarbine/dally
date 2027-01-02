// What's particular to each pinball table, in the Rust core's order: `TABLES` in
// crates/pinball/src/table.rs. The theme picks the table. The plain one is for a theme without
// a table of its own, and takes the theme's colors. The colors are in tables.css.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A table whose file is missing gets plain shapes.
import { appearance, type ThemeName } from "../theme";
import { arcadeSounds } from "./arcade-sounds";
import { fairSounds } from "./fair-sounds";
import { forgeSounds } from "./forge-sounds";
import { kitchenSounds } from "./kitchen-sounds";
import { mineSounds } from "./mine-sounds";
import { reefSounds } from "./reef-sounds";
import type { TableSounds } from "./sounds";
import "./tables.css";

export interface TableLook {
  /** Its artwork's file, and its class. */
  id: string;
  /** The theme it's for. */
  theme?: ThemeName;
  /** What the end of a game calls the lights that were lit. */
  lit: string;
  /** And how many jobs were finished. */
  made: string;
  /** What each job makes, and a plain shape for it, drawn 48 across. */
  jobs: { name: string; shape: string }[];
  /** What a job asks for, for bumpers, ramps, banks of targets, chopping, the geode, going around on a pinwheel, the little machine, and then each hole. */
  steps: string[];
  /** In front of each hole, where the arrow to it goes, and how far it's turned if that isn't pointing up, in degrees. */
  arrows: [number, number, number?][];
  /** And in front of each bank, if a job asks for one or it's in the way of a little machine, with how far it's turned from pointing up, in degrees. */
  banks?: [number, number, number][];
  /** The ramps that are tunnels, and the openings that show the ball, as how far along each starts and ends. One that ends where it starts is round. */
  tunnels: Record<number, [number, number][]>;
  /** What's walled in, where no ball can get, as a path. It's as high as the walls. A table with artwork draws its own. */
  solids: string;
  /** The little machine on it, if there is one. */
  small?: TableLook;
  /** The points are on reels that roll, as on an old machine. */
  reels?: boolean;
  /** Without any, it borrows the theme's. */
  sounds?: TableSounds;
}

export const TABLES: TableLook[] = [
  { id: "plain", lit: "", made: "", jobs: [], steps: [], arrows: [], tunnels: {}, solids: "M0 9L.8 10.1L0 11.4zM9.2 9L8.4 10.1L9.2 11.4z" },
  {
    id: "forge",
    theme: "ember",
    lit: "Lanterns lit",
    made: "Pieces forged",
    jobs: [
      { name: "Nail", shape: "M15 6h18l-3 7h-3.5L24 43l-3.5-30H18z" },
      { name: "Horseshoe", shape: "M12 5h7.5C14 14 15 34 24 34S34 14 28.5 5H36C46 22 41 43 24 43S2 22 12 5z" },
      { name: "Key", shape: "M24 4a10 10 0 014 19.200V30h7v5h-7v3h5v5H20V23.200A10 10 0 0124 4zM24 9.5a4.5 4.5 0 100 9 4.5 4.5 0 000-9z" },
      { name: "Bell", shape: "M21 5h6v4c7 2 9 8 9 15 0 6 2 9 6 12H6c4-3 6-6 6-12 0-7 2-13 9-15zM19 38h10a5 5 0 01-10 0z" },
      { name: "Sword", shape: "M24 2l4.5 7v20H35v5h-7.5v5a4 4 0 11-7 0v-5H13v-5h6.5V9z" },
    ],
    steps: ["Hammer", "Bend", "", "", "", "", "", "Heat", "Quench"],
    arrows: [[4.6, 9.45], [8.5, 8.8]],
    tunnels: { 1: [[0, 0.55], [1.73, 1.73], [4.03, 4.03], [8.98, 9.62], [11, Infinity]] },
    solids: "M1.2 7.6L4.6 6.1L8 7.6V8.5L7 8.2H5.2V7.2H4V8.2H2.2L1.2 8.5z",
    sounds: forgeSounds,
  },
  {
    id: "reef",
    theme: "ocean",
    lit: "Pearls found",
    made: "Treasures raised",
    jobs: [
      { name: "Anchor", shape: "M24 3a5 5 0 012 9.600V17h7v4h-7v19c6-1 10-4 12-9l-4 1 6-9 5 10-3-1c-2 8-9 13-18 13S8 40 6 32l-3 1 5-10 6 9-4-1c2 5 6 8 12 9V21h-7v-4h7v-4.400A5 5 0 0124 3z" },
      { name: "Wheel", shape: "M24 8a16 16 0 100 32 16 16 0 000-32zM24 14a10 10 0 110 20 10 10 0 010-20z" },
      { name: "Helmet", shape: "M24 5c11 0 16 8 16 17v9h4v10H4V31h4v-9C8 13 13 5 24 5zM24 14a8 8 0 100 16 8 8 0 000-16z" },
      { name: "Spyglass", shape: "M5 34l16-13 4 5L9 39zM23 18l9-7 5 7-9 7zM35 8l5-4 6 9-5 4z" },
      { name: "Chest", shape: "M4 22c0-9 4-13 10-13h20c6 0 10 4 10 13zM4 25h15v6h10v-6h15v15H4z" },
    ],
    steps: ["Bounce", "Surf", "Float", "", "", "", "", "Dive", "Haul"],
    arrows: [[3.05, 6.6], [6.15, 6.85]],
    banks: [[1.8, 10.95, -90], [7.4, 10.95, 90]],
    tunnels: { 1: [[0, 0.45], [3.6, 3.6], [8.8, 9.5], [10.62, Infinity]] },
    solids: "M1.1 6L2.88 7.9V8.100H1.72V8.2L1.1 8.4zM8.1 6L6.32 7.9V8.100H7.48V8.2L8.1 8.4z",
    sounds: reefSounds,
  },
  {
    id: "kitchen",
    theme: "sage",
    lit: "Produce ripened",
    made: "Dishes served",
    jobs: [
      { name: "Salad", shape: "M4 24H44C44 34 37 41 29 42V44H19V42C11 41 4 34 4 24zM9 21C5 14 10 7 18 9 19 4 28 3 30 8 38 5 44 13 39 21z" },
      { name: "Soup", shape: "M4 24H44C44 34 37 41 29 42V44H19V42C11 41 4 34 4 24zM14 20c-4-5 3-8 0-14 6 5 0 9 3 14zM23 20c-4-5 3-8 0-14 6 5 0 9 3 14zM32 20c-4-5 3-8 0-14 6 5 0 9 3 14z" },
      { name: "Skewer", shape: "M23 1h2v5h-2zM17 7h14v10H17zM24 18.500a7 7 0 100 14 7 7 0 000-14zM17 34h14v7H17zM23 42h2v5h-2z" },
      { name: "Pie", shape: "M24 9C36 9 45 16 46 25H2C3 16 12 9 24 9zM4 28H44L39 40H9z" },
      { name: "Stew", shape: "M21 5h6v4c9 1 15 5 15 10H6C6 14 12 10 21 9zM7 22H41V38a5 5 0 01-5 5H12a5 5 0 01-5-5zM1 25h4v6H1zM43 25h4v6h-4z" },
    ],
    steps: ["Sizzle", "Stir", "Season", "Chop", "", "", "", "Simmer", "Serve"],
    arrows: [[2.5, 5.55], [4.3, 5.86]],
    banks: [[1.8, 10.93, -90]],
    tunnels: { 1: [[0, 0.45], [4.4, 4.4], [6.35, 7.1], [7.85, Infinity]] },
    solids: "M1.1 6L2.29 7.4V8H1.1zM8.1 6.1L6.32 7.9V8.100H7.48V8.2L8.1 8.4z",
    sounds: kitchenSounds,
  },
  {
    id: "mine",
    theme: "amethyst",
    lit: "Gems found",
    made: "Stones polished",
    jobs: [
      { name: "Ammonite", shape: "M24 5a19 19 0 100 38 19 19 0 000-38zM24 15a9 9 0 110 18 9 9 0 010-18z" },
      { name: "Agate", shape: "M22 6C34 4 44 13 42 25S31 44 20 42 4 31 6 20 12 8 22 6zM23 15c-7 1-9 6-8 11s5 8 10 7 9-5 8-10-4-9-10-8z" },
      { name: "Trilobite", shape: "M24 4c9 0 15 5 15 13H9C9 9 15 4 24 4zM10 20H38L36 32H12zM13 35H35Q31 44 24 45 17 44 13 35z" },
      { name: "Quartz", shape: "M24 2L34 13V35L24 46 14 35V13z" },
      { name: "Amethyst", shape: "M16 4H32L42 14V34L32 44H16L6 34V14zM19 13L15 17V31L19 35H29L33 31V17L29 13z" },
    ],
    steps: ["Chip", "Haul", "Blast", "", "Crack", "", "", "Dig", "Polish"],
    arrows: [[6.5, 6.2], [1.66, 10.02]],
    banks: [[1.8, 11.09, -90], [7.4, 10.95, 90]],
    tunnels: { 1: [[0, 0.45], [6.45, 7], [8.15, Infinity]] },
    solids: "M0 5A5 5 0 011.5 1.43V5.1L2.95 6.9V8.100H1.75V8.8H1.05V9.2A1.05 1.05 0 000 10.25zM8.1 6.1L6.32 7.9V8.100H7.48V8.2L8.1 8.4zM2 1.01L3.05 1.75L2.95 .44z",
    sounds: mineSounds,
  },
  {
    id: "fair",
    lit: "Balloons blown up",
    made: "Prizes won",
    jobs: [
      { name: "Kazoo", shape: "M1 29L8 26 14 18 38 8Q45 7 47 13T42 22L18 33 9 32 3 35zM19 16L17 11 14 12 12 6 26 0 29 6 26 7 28 12z" },
      { name: "Goldfish", shape: "M4 24C9 13 24 12 32 22L45 13Q40 24 45 35L32 26C24 36 9 35 4 24z" },
      { name: "Kite", shape: "M24 2L40 19 24 42 8 19z" },
      { name: "Teddy bear", shape: "M12 5a7 7 0 018 3h8a7 7 0 118 9 16 16 0 11-24 0 7 7 0 010-12z" },
      { name: "Pinwheel", shape: "M24 20V2Q38 4 38 14zM28 20L44 10Q48 24 38 28zM24 20L4 12Q2 26 14 28zM22 24h4v22h-4z" },
    ],
    steps: ["Bump", "Coast", "Topple", "", "", "Spin", "", "Honk", "Fire"],
    arrows: [[5.42, 6.72], [8.65, 6]],
    banks: [[1.8, 10.93, -90], [7.4, 10.95, 90]],
    tunnels: { 1: [[0, 0.45], [5.2, Infinity]] },
    solids: "M1.1 6.1L2.88 7.9V8.100H1.72V8.2L1.1 8.4zM8.1 6.1L6.32 7.9V8.100H7.48V8.2L8.1 8.4z",
    sounds: fairSounds,
  },
  {
    id: "arcade",
    theme: "dalliance",
    lit: "Lamps lit",
    made: "Suits finished",
    jobs: [
      { name: "Spades", shape: "M24 4C34 14 42 21 42 28A9 9 0 0126 34C26 38 28 41 30 43H18C20 41 22 38 22 34A9 9 0 016 28C6 21 14 14 24 4z" },
      { name: "Hearts", shape: "M24 43C10 31 4 24 4 16A10.500 10.500 0 0124 12 10.500 10.500 0 0144 16C44 24 38 31 24 43z" },
      { name: "Clubs", shape: "M24 4A9.500 9.500 0 0132 19 9.500 9.500 0 1126 31C26 37 28 41 30 43H18C20 41 22 37 22 31A9.500 9.500 0 1116 19 9.500 9.500 0 0124 4z" },
      { name: "Diamonds", shape: "M24 3C28 11 33 17 40 24 33 31 28 37 24 45 20 37 15 31 8 24 15 17 20 11 24 3z" },
    ],
    steps: ["Bump", "Ramp", "Deal", "", "", "", "Dive", "Sink", "Scoop"],
    arrows: [[2.12, 6.05, 90], [8.65, 6.2]],
    banks: [[1.8, 10.93, -90], [7.4, 10.95, 90]],
    tunnels: { 1: [[0, 0.5], [11.5, Infinity]] },
    solids: "M3.2 6.2L1.1 7.3V8.4L1.62 8.2V8.100H2.78V8.65H3.2zM6 6.2L8.1 7.3V8.4L7.58 8.2V8.100H6.42V8.65H6z",
    small: { id: "arcade-small", lit: "", made: "", jobs: [], steps: [], arrows: [], banks: [[1.9, 10.95, -90], [8.1, 10.95, 90]], tunnels: {}, solids: "" },
    reels: true,
    sounds: arcadeSounds,
  },
];

/** The current theme's table, or the plain one. */
export const themeTable = () => Math.max(0, TABLES.findIndex((t) => t.theme === appearance().theme));

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

/** A table's drawings, as symbols for the page to hold, and a function that gives one or its stand-in. */
export function drawing(id: string) {
  const file = files[`./${id}.svg`] ?? "";
  // A little machine's are on the page along with its table's, so they can't have the same names.
  const names = id.endsWith("-small") ? "pb-small" : "pb";
  return {
    symbols: file && `<div class="pb-symbols" aria-hidden="true">${file}</div>`,
    art: (name: string, plain: string, viewBox = "-50 -50 100 100") =>
      file.includes(`id="${names}-${name}"`) ? `<svg class="pb-art ${name}" viewBox="${viewBox}" aria-hidden="true"><use href="#${names}-${name}"/></svg>` : plain,
  };
}
