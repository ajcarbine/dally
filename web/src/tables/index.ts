// What's particular to each pinball table, in the Rust core's order: `TABLES` in
// crates/pinball/src/table.rs. The theme picks the table. The plain one is for every theme without
// a table of its own yet, and takes the theme's colors. The colors are in tables.css.
//
// The .svg files are © We Deftly LLC, all rights reserved, and not under the MIT license: see
// LICENSE in this folder. A table whose file is missing gets plain shapes.
import { appearance, type ThemeName } from "../theme";
import { forgeSounds } from "./forge-sounds";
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
  /** What a job asks for, for bumpers, ramps, and then each hole. */
  steps: string[];
  /** In front of each hole, where the arrow to it goes. */
  arrows: [number, number][];
  /** The ramps that are tunnels, and the openings that show the ball, as how far along each starts and ends. One that ends where it starts is round. */
  tunnels: Record<number, [number, number][]>;
  /** What's walled in, where no ball can get, as a path. It's as high as the walls. A table with artwork draws its own. */
  solids: string;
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
    steps: ["Hammer", "Bend", "Heat", "Quench"],
    arrows: [[4.6, 9.45], [8.5, 8.8]],
    tunnels: { 1: [[0, 0.55], [1.73, 1.73], [4.03, 4.03], [8.98, 9.62], [11, Infinity]] },
    solids: "M1.2 7.6L4.6 6.1L8 7.6V8.5L7 8.2H5.2V7.2H4V8.2H2.2L1.2 8.5z",
    sounds: forgeSounds,
  },
];

/** The current theme's table, or the plain one. */
export const themeTable = () => Math.max(0, TABLES.findIndex((t) => t.theme === appearance().theme));

const files = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });

/** A table's drawings, as symbols for the page to hold, and a function that gives one or its stand-in. */
export function drawing(id: string) {
  const file = files[`./${id}.svg`] ?? "";
  return {
    symbols: file && `<div class="pb-symbols" aria-hidden="true">${file}</div>`,
    art: (name: string, plain: string, viewBox = "-50 -50 100 100") =>
      file.includes(`id="pb-${name}"`) ? `<svg class="pb-art ${name}" viewBox="${viewBox}" aria-hidden="true"><use href="#pb-${name}"/></svg>` : plain,
  };
}
