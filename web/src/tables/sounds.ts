// What a pinball table can make a sound for. A table without sounds of its own borrows the theme's.
import { play, playParts, type Sound } from "../sound";
import type { Part } from "../sounds";

export interface Hit {
  /** Which of its kind it was, from 0. */
  which: number;
  /** How hard, from 0 to 1. */
  hard: number;
  /** Things hit since the ball was last on a flipper. */
  run: number;
  /**
   * How lit a light is, from 0 to 1, or how many ramps in a row this was, from 1. For a chop, the piece: 0 is a
   * whole vegetable, 1 and 2 are halves, and the rest are slices.
   */
  high: number;
  /** The ball is under water. */
  under: boolean;
}

type Borrowed = Sound | ((hit: Hit) => [Sound, number]);
const BORROWED = {
  launch: "shoot",
  flip: "stick",
  nudge: "thud",
  bumper: ({ which }) => ["paddle", [1, 1.25, 1.5][which % 3]],
  sling: "tap",
  knock: () => ["note", 0.6],
  light: "clink",
  drop: () => ["smash", 1.2],
  bank: "smash",
  roll: () => ["note", 1.2],
  set: () => ["clink", 1.3],
  spin: "note",
  lane: "catch",
  caught: "catch",
  thrown: "sweep",
  climb: () => ["sweep", 1.3],
  ramp: "clink",
  step: () => ["catch", 1.3],
  job: "win",
  extra: () => ["catch", 1.5],
  blown: "sweep",
  hot: "win",
  splash: undefined,
  chop: undefined,
  chopped: undefined,
  cleared: undefined,
  burning: undefined,
  cooled: undefined,
  returned: "undo",
  lost: "lost",
  over: "lost",
} satisfies Record<string, Borrowed | undefined>;

export type TableSound = keyof typeof BORROWED;
export type TableSounds = Record<TableSound, (hit: Hit) => Part[]>;

export function playHit(sounds: TableSounds | undefined, name: TableSound, hit: Partial<Hit> = {}) {
  const all = { which: 0, hard: 0.5, run: 0, high: 0, under: false, ...hit };
  if (sounds) return playParts(`table ${name}`, () => sounds[name](all));
  const borrowed: Borrowed | undefined = BORROWED[name];
  if (typeof borrowed === "function") play(...borrowed(all));
  else if (borrowed) play(borrowed);
}
