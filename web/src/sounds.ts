// Every sound, as the parts it's made of. They're made in code, so there's nothing to download or
// license, apart from cards, which are recordings (see card-sounds/). sound.ts plays them.
import type { ThemeName } from "./theme";

/** Noise with only what's around a pitch let through, below it, or above it. */
export type Noise = "noise" | "rumble" | "hiss";

/** One part of a sound. Times are in seconds, and pitches in hertz. */
export interface Tone {
  /** A steady wave, or noise with only what's around `from` let through, below it, or above it. */
  wave: OscillatorType | Noise;
  from: number;
  /** Where the pitch slides to by the end. */
  to?: number;
  length: number;
  loud: number;
  at?: number;
  /** How long it takes to reach full volume. */
  rise?: number;
  /**
   * How hard it's pushed before it's squared off, from about 2 for warm to 12 for gritty. Low
   * sounds need it: the overtones it adds are all a phone's speaker can play of them.
   */
  drive?: number;
  /** How unsteady it is, from 0 to 1. */
  roil?: number;
}
/** Any one of the recordings of this kind. */
export interface Recording {
  recording: "place" | "slide";
  loud: number;
  at?: number;
}
export type Part = Tone | Recording;

const notes = (pitches: number[], apart: number, length: number, loud: number): Part[] =>
  pitches.map((from, i) => ({ wave: "sine", from, length, loud, at: i * apart }));

export const between = (least: number, most: number) => least + Math.random() * (most - least);

/** Cards going down one after another, not quite evenly, and the last one a little firmer. */
function dealt(): Recording[] {
  const cards = 10;
  let at = 0;
  return Array.from({ length: cards }, (_, i) => {
    const last = i === cards - 1;
    if (last) at += 0.05;
    const card: Recording = { recording: last ? "place" : "slide", loud: last ? 1 : between(0.45, 0.75), at };
    at += between(0.055, 0.085);
    return card;
  });
}

/** A tile touching another. */
const knock = (pitch: number, loud = 1, at = 0): Tone[] => [
  { wave: "sine", from: pitch, to: pitch * 0.86, length: 0.08, loud: 0.42 * loud, at },
  { wave: "noise", from: 1800, length: 0.018, loud: 0.28 * loud, at },
];

/** Tiles being mixed, where `one` is a tile hitting another. */
const mixed = (one: (at: number, loud: number) => Tone[]) =>
  Array.from({ length: 16 }, (_, i) => one(i * 0.045 + between(0, 0.04), between(0.25, 0.7))).flat();

/** A glass bead landing in a wooden pit: a hard tick, and a short knock from the board. */
const clack = (pitch: number, loud = 1, at = 0): Tone[] => [
  { wave: "noise", from: 3400, length: 0.012, loud: 0.5 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 2.9, length: 0.035, loud: 0.16 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 0.55, to: pitch * 0.45, length: 0.07, loud: 0.4 * loud, at, rise: 0.002 },
];
/** Stones put down together, where `one` is one of them. */
const handful = (one: (at: number, loud: number) => Tone[]) => Array.from({ length: 6 }, (_, i) => one(i * 0.035 + between(0, 0.025), between(0.35, 0.8))).flat();

/** Bubbles going one after another, each a little higher. */
const pops = (count: number) => (): Tone[] =>
  Array.from({ length: count }, (_, i) => {
    const from = 380 * 1.09 ** i * between(0.95, 1.05);
    return { wave: "sine", from, to: from * 2.1, length: 0.06, loud: 0.4, at: i * 0.028 };
  });

/**
 * An explosion. It's all noise, since one clear note sliding down sounds like a drum. It churns,
 * and comes back off things around it at uneven times. Less `open` is more muffled.
 */
const blast = (open = 1): Tone[] => [
  { wave: "rumble", from: 2600 * open, to: 300 * open, length: 0.11, loud: 0.77, rise: 0.001, drive: 4 },
  { wave: "rumble", from: 95, to: 48, length: 0.9, loud: 0.59, rise: 0.004, drive: 36 },
  { wave: "rumble", from: 1000 * open, to: 120, length: 1.15, loud: 0.7, rise: 0.005, drive: 8, roil: 0.45 },
  { wave: "rumble", from: 650 * open, to: 105, length: 1, loud: 0.48, at: between(0.09, 0.13), rise: 0.025, drive: 9, roil: 0.6 },
  { wave: "noise", from: 560 * open, to: 190, length: 1.5, loud: 0.48, at: 0.02, rise: 0.02, drive: 9, roil: 0.7 },
  { wave: "rumble", from: 430 * open, to: 85, length: 1.2, loud: 0.36, at: between(0.25, 0.33), rise: 0.05, drive: 12, roil: 0.7 },
  { wave: "rumble", from: 270, to: 65, length: 2.8, loud: 0.48, at: 0.05, rise: 0.15, drive: 16, roil: 0.8 },
];

/** A smaller one, over sooner, since one can set off another. */
const smallBlast = (open = 1): Tone[] => [
  { wave: "rumble", from: 3000 * open, to: 420 * open, length: 0.08, loud: 0.59, rise: 0.001, drive: 4 },
  { wave: "rumble", from: 120, to: 60, length: 0.4, loud: 0.42, rise: 0.003, drive: 28 },
  { wave: "rumble", from: 1200 * open, to: 170, length: 0.5, loud: 0.56, rise: 0.004, drive: 7, roil: 0.45 },
  { wave: "noise", from: 700 * open, to: 240, length: 0.65, loud: 0.39, at: 0.015, rise: 0.015, drive: 8, roil: 0.65 },
  { wave: "rumble", from: 520 * open, to: 110, length: 0.55, loud: 0.31, at: between(0.07, 0.11), rise: 0.03, drive: 11, roil: 0.7 },
];

/** `count` things coming down after a blast, fewer and quieter as they go. */
const falling = (count: number, from: number, to: number, one: (at: number, loud: number) => Tone[]) =>
  Array.from({ length: count }, () => {
    const late = Math.random() ** 1.6;
    return one(from + late * (to - from), (1 - 0.75 * late) * between(0.4, 1));
  }).flat();

const dirt = (count: number, from: number, to: number) =>
  falling(count, from, to, (at, loud) => [{ wave: "noise", from: between(450, 1300), length: between(0.04, 0.09), loud: 0.4 * loud, at, rise: 0.005 }]);

export const SOUNDS = {
  /* For any game */
  place: [
    { wave: "sine", from: 540, to: 430, length: 0.09, loud: 0.5 },
    { wave: "noise", from: 1800, length: 0.02, loud: 0.35 },
  ],
  note: [{ wave: "sine", from: 860, to: 780, length: 0.05, loud: 0.24 }],
  link: [
    { wave: "triangle", from: 392, length: 0.08, loud: 0.32 },
    { wave: "triangle", from: 587.33, length: 0.13, loud: 0.35, at: 0.045 },
  ],
  erase: [{ wave: "sine", from: 400, to: 250, length: 0.09, loud: 0.4 }],
  undo: [{ wave: "sine", from: 300, to: 390, length: 0.08, loud: 0.34 }],
  // Two low notes that rub against each other.
  wrong: [
    { wave: "triangle", from: 208, to: 165, length: 0.17, loud: 0.42 },
    { wave: "triangle", from: 221, to: 175, length: 0.17, loud: 0.36 },
    { wave: "noise", from: 700, length: 0.025, loud: 0.4 },
  ],
  // Starts just after the move that did it.
  win: notes([523.25, 659.25, 783.99, 1046.5], 0.095, 0.42, 0.32).map((p) => ({ ...p, at: p.at! + 0.1 })),

  /* Squares */
  open: [
    { wave: "noise", from: 1100, length: 0.045, loud: 0.5 },
    { wave: "sine", from: 620, to: 560, length: 0.05, loud: 0.22 },
  ],
  sweep: [{ wave: "noise", from: 600, to: 2400, length: 0.3, loud: 1.1, rise: 0.05 }],
  mine: () => [...blast(), ...dirt(10, 0.25, 1.3)],

  /* Cards */
  card: [{ recording: "place", loud: 1 }],
  deal: dealt,
  // Hearts or spades are broken. It starts just after the card that did it.
  break: () => [
    { wave: "noise", from: 2600, to: 1300, length: 0.05, loud: 0.95, at: 0.05, rise: 0.001 },
    { wave: "triangle", from: 740, to: 600, length: 0.09, loud: 0.45, at: 0.05, rise: 0.001 },
    ...falling(7, 0.09, 0.42, (at, loud) => [{ wave: "triangle", from: between(900, 2100), length: between(0.04, 0.08), loud: 0.38 * loud, at, rise: 0.001 }]),
  ],

  /* Tiles */
  tile: knock(620, 0.6),
  match: [...knock(620, 0.9), ...knock(830, 0.9, 0.07)],
  tiles: () => mixed((at, loud) => knock(between(430, 900), loud, at)),

  /* Blocks */
  // It scrapes along, then stops.
  slide: [
    { wave: "noise", from: 700, to: 1000, length: 0.1, loud: 0.5, rise: 0.025, roil: 0.4 },
    { wave: "rumble", from: 900, to: 260, length: 0.07, loud: 0.8, at: 0.085, rise: 0.001 },
    { wave: "triangle", from: 230, to: 190, length: 0.08, loud: 0.38, at: 0.085 },
  ],

  /* Stones */
  // One dropped in with the others, and a handful.
  stone: () => clack(between(640, 760)),
  stones: () => handful((at, loud) => clack(between(560, 880), loud, at)),

  /* Bubbles */
  shoot: [
    { wave: "sine", from: 240, to: 520, length: 0.09, loud: 0.34 },
    { wave: "noise", from: 900, to: 2200, length: 0.1, loud: 0.3, rise: 0.02 },
  ],
  stick: [{ wave: "sine", from: 330, to: 270, length: 0.07, loud: 0.4 }],
  pop: pops(3),
  pops: pops(8),
  thud: [
    { wave: "rumble", from: 700, to: 110, length: 0.2, loud: 0.9 },
    { wave: "triangle", from: 150, to: 75, length: 0.18, loud: 0.5 },
  ],

  /* Balls and bricks */
  paddle: [{ wave: "triangle", from: 260, to: 220, length: 0.08, loud: 0.42 }],
  tap: [{ wave: "triangle", from: 500, to: 460, length: 0.06, loud: 0.32 }],
  smash: [
    { wave: "triangle", from: 660, to: 520, length: 0.1, loud: 0.32 },
    { wave: "noise", from: 1500, to: 700, length: 0.08, loud: 0.34 },
  ],
  clink: [
    { wave: "sine", from: 1480, length: 0.09, loud: 0.16 },
    { wave: "sine", from: 2230, length: 0.06, loud: 0.08 },
  ],
  burst: () => smallBlast(),
  catch: notes([587.33, 880], 0.07, 0.16, 0.28),
  lost: [{ wave: "triangle", from: 330, to: 130, length: 0.34, loud: 0.4 }],
} satisfies Record<string, Part[] | (() => Part[])>;

export type Sound = keyof typeof SOUNDS;
export const ALL = Object.keys(SOUNDS) as Sound[];

/* ---------- Themes ---------- */
/** Something struck or plucked. Each overtone is how many times the pitch, how loud, and how long. */
const struck =
  (overtones: [number, number, number][], rise = 0.004) =>
  (pitch: number, loud = 1, at = 0, long = 1): Tone[] =>
    overtones.map(([times, l, length]) => ({ wave: "sine", from: pitch * times, length: length * long, loud: l * loud, at, rise }));

const glass = struck([[1, 0.24, 0.42], [2.76, 0.12, 0.26], [5.4, 0.05, 0.14]]);
const wood = struck([[1, 0.55, 0.12], [3.93, 0.16, 0.05], [9.2, 0.06, 0.02]]);
const string = struck([[1, 0.3, 0.4], [2, 0.16, 0.28], [3, 0.1, 0.2], [4, 0.05, 0.13], [5, 0.04, 0.09]]);
const pluck = struck([[1, 0.4, 0.3], [2, 0.08, 0.12]]);
// Overtones that don't line up, and a start hard enough to click, are what make it iron.
export const anvil = struck([[1, 0.2, 0.5], [1.47, 0.12, 0.38], [2.09, 0.13, 0.42], [2.56, 0.07, 0.25], [3.39, 0.06, 0.2], [4.97, 0.03, 0.1]], 0.001);

/** A hammer landing: the bite of it, and the weight behind it. */
export const hammer = (loud = 1, at = 0): Tone[] => [
  { wave: "hiss", from: 4200, length: 0.014, loud: 0.3 * loud, at, rise: 0.0005 },
  { wave: "sine", from: 210, to: 150, length: 0.17, loud: 0.32 * loud, at, rise: 0.001, drive: 3 },
  { wave: "rumble", from: 1500, to: 280, length: 0.06, loud: 0.4 * loud, at, rise: 0.001, drive: 4 },
];
/** Water on something hot. */
export const sizzle = (loud: number, at = 0, length = 0.28): Tone[] => [{ wave: "hiss", from: 3200, to: 6500, length, loud: 0.3 * loud, at, rise: 0.012, roil: 0.6 }];

const bubble = (pitch: number, loud = 1, at = 0): Tone[] => [{ wave: "sine", from: pitch, to: pitch * 1.9, length: 0.085, loud: 0.42 * loud, at, rise: 0.006 }];

/* A tile touching another. Sage's is only wood. */
const chink = (pitch: number, loud = 1, at = 0, long = 0.35): Tone[] => [{ wave: "hiss", from: 5200, length: 0.012, loud: 0.3 * loud, at, rise: 0.001 }, ...glass(pitch, loud, at, long)];
const plate = (pitch: number, loud = 1, at = 0, long = 0.25): Tone[] => [...hammer(0.4 * loud, at), ...anvil(pitch, 0.6 * loud, at, long)];
const pebble = (pitch: number, loud = 1, at = 0): Tone[] => [{ wave: "noise", from: pitch * 3.4, length: 0.02, loud: 0.8 * loud, at, rise: 0.001 }, ...bubble(pitch, 0.9 * loud, at)];

/* One stone landing in Mancala. Ember's are coals, Ocean's are shells on sand, and Sage's are seeds in a clay dish. */
const coal = (loud: number, at: number): Tone[] => [
  { wave: "noise", from: between(1500, 2300), to: 700, length: 0.045, loud: 0.75 * loud, at, rise: 0.001, drive: 3, roil: 0.5 },
  { wave: "rumble", from: 520, to: 170, length: 0.07, loud: 0.5 * loud, at, rise: 0.002, drive: 3 },
  ...sizzle(0.14 * loud, at + 0.02, 0.1),
];
const shell = (pitch: number, loud = 1, at = 0): Tone[] => [
  { wave: "noise", from: 2600, to: 1500, length: 0.03, loud: 0.5 * loud, at, rise: 0.002 },
  { wave: "triangle", from: pitch, to: pitch * 0.94, length: 0.05, loud: 0.26 * loud, at, rise: 0.001 },
];
const seed = (pitch: number, loud = 1, at = 0): Tone[] => [{ wave: "noise", from: 2200, length: 0.014, loud: 0.4 * loud, at, rise: 0.001 }, ...wood(pitch, 0.55 * loud, at, 0.7)];

/** `count` of them, quickly, each a little higher. */
const rising = (count: number, pitch: number, one: (pitch: number, at: number) => Tone[], apart = 0.028) =>
  Array.from({ length: count }, (_, i) => one(pitch * 1.09 ** i * between(0.98, 1.02), i * apart)).flat();
/** Each of these pitches in turn. */
const inTurn = (pitches: number[], apart: number, one: (pitch: number, at: number) => Tone[]) => pitches.flatMap((p, i) => one(p, i * apart));

/** The tune every win plays. */
const winning = (one: (pitch: number, at: number) => Tone[]) => [523.25, 659.25, 783.99, 1046.5].flatMap((p, i) => one(p, 0.1 + i * 0.095));

/** What a theme leaves out comes from `SOUNDS`. A sound means the same thing in all of them. */
export const THEMED: Partial<Record<ThemeName, Partial<Record<Sound, () => Part[]>>>> = {
  // Glass
  amethyst: {
    place: () => glass(1046.5, 0.8, 0, 0.8),
    note: () => glass(1568, 0.4, 0, 0.45),
    link: () => [...glass(783.99, 0.7, 0, 0.7), ...glass(1174.66, 0.8, 0.06)],
    erase: () => [...glass(880, 0.6, 0, 0.4), ...glass(659.25, 0.6, 0.05, 0.5)],
    undo: () => [...glass(659.25, 0.5, 0, 0.4), ...glass(880, 0.5, 0.05, 0.4)],
    wrong: () => [...glass(277, 1.2, 0, 0.7), ...glass(294, 1.2, 0, 0.7)],
    win: () => winning((p, at) => glass(p, 1, at, 2)),
    open: () => glass(1174.66, 0.4, 0, 0.3),
    sweep: () => rising(7, 880, (p, at) => glass(p, 0.5, at, 0.5), 0.035),
    slide: () => [{ wave: "hiss", from: 3400, to: 4600, length: 0.1, loud: 0.1, rise: 0.025, roil: 0.5 }, ...glass(587.33, 0.8, 0.085, 0.45)],
    tile: () => chink(1318.51, 0.6),
    match: () => [...chink(1318.51, 0.9), ...chink(1760, 0.9, 0.07, 0.6)],
    tiles: () => mixed((at, loud) => chink(between(1050, 2100), loud, at)),
    stone: () => chink(between(1480, 1760), 0.5, 0, 0.25),
    stones: () => handful((at, loud) => chink(between(1250, 2200), 0.6 * loud, at, 0.3)),
    shoot: () => [{ wave: "sine", from: 520, to: 1150, length: 0.09, loud: 0.26, rise: 0.006 }, ...glass(1568, 0.3, 0.02, 0.4)],
    stick: () => glass(698.46, 0.7, 0, 0.35),
    pop: () => rising(3, 988, (p, at) => glass(p, 0.74, at, 0.35)),
    pops: () => rising(8, 988, (p, at) => glass(p, 0.6, at, 0.4)),
    // A geode, cracked open.
    break: () => [...crack(1500, 0.9), ...glass(392, 0.7, 0.05, 0.4), ...shards(8, 0.08, 0.5, 0.75)],
    thud: () => [...glass(196, 1.3, 0, 0.6), ...glass(311, 0.6, 0.01, 0.5), { wave: "rumble", from: 700, to: 140, length: 0.14, loud: 0.5 }],
    paddle: () => glass(523.25, 0.9, 0, 0.4),
    tap: () => glass(880, 0.6, 0, 0.28),
    smash: () => [...glass(1174.66, 0.6, 0, 0.35), ...shards(3, 0.01, 0.12, 0.6)],
    clink: () => glass(2093, 0.55, 0, 0.3),
    catch: () => inTurn([1174.66, 1760], 0.07, (p, at) => glass(p, 0.6, at, 0.7)),
    lost: () => inTurn([783.99, 587.33, 392], 0.1, (p, at) => glass(p, 0.8, at, 0.8)),
    // It shatters, and the pieces ring as they land.
    mine: () => [...blast(1.1), ...shards(26, 0.03, 1.5, 1)],
    burst: () => [...smallBlast(1.1), ...shards(11, 0.02, 0.55, 0.75)],
  },
  // A forge
  ember: {
    place: () => [...hammer(0.8), ...anvil(1245, 0.6, 0, 0.7)],
    note: () => [...hammer(0.15), ...anvil(1865, 0.32, 0, 0.35)],
    link: () => [...hammer(0.6), ...anvil(1109, 0.5, 0, 0.5), ...hammer(0.8, 0.09), ...anvil(1480, 0.6, 0.09, 0.8)],
    // Hot iron into water.
    erase: () => sizzle(0.8, 0, 0.24),
    undo: () => [...hammer(0.2), ...anvil(1245, 0.28, 0, 0.3), ...hammer(0.2, 0.06), ...anvil(1661, 0.28, 0.06, 0.3)],
    // A dead blow, with no ring to it.
    wrong: () => [...hammer(1), ...anvil(392, 1, 0, 0.32), ...anvil(415, 1, 0, 0.32)],
    win: () => [...winning((p, at) => [...hammer(0.45, at), ...anvil(p * 2, 0.6, at, 1.2)]), ...anvil(2093, 0.35, 0.385, 2.4)],
    open: () => [...hammer(0.3), ...anvil(932, 0.35, 0, 0.25)],
    // The bellows.
    sweep: () => [{ wave: "noise", from: 380, to: 1500, length: 0.42, loud: 0.42, rise: 0.12, drive: 4, roil: 0.4 }],
    slide: () => [{ wave: "noise", from: 1300, to: 1900, length: 0.11, loud: 0.4, rise: 0.025, drive: 4, roil: 0.6 }, ...hammer(0.6, 0.09), ...anvil(494, 0.5, 0.09, 0.3)],
    tile: () => plate(1396.91, 0.6),
    match: () => [...plate(1396.91), ...plate(1864.66, 0.9, 0.07, 0.5)],
    tiles: () => mixed((at, loud) => plate(between(1000, 2100), loud, at)),
    stone: () => coal(1, 0),
    stones: () => handful((at, loud) => coal(loud, at)),
    shoot: () => [...hammer(0.35), { wave: "noise", from: 500, to: 2100, length: 0.15, loud: 0.5, rise: 0.02, drive: 3 }],
    stick: () => [...hammer(0.55), ...anvil(622, 0.4, 0, 0.2)],
    pop: () => rising(3, 1109, (p, at) => anvil(p, 0.62, at, 0.25)),
    pops: () => rising(8, 1109, (p, at) => anvil(p, 0.58, at, 0.3)),
    // Iron that's gone brittle.
    break: () => [...hammer(1, 0.05), ...anvil(1661, 0.5, 0.05, 0.25), ...scraps(5, 0.1, 0.45, 0.7)],
    thud: () => [...hammer(0.95), ...anvil(233, 0.6, 0, 0.45)],
    paddle: () => [...hammer(0.4), ...anvil(587.33, 0.6, 0, 0.35)],
    tap: () => [...hammer(0.3), ...anvil(1109, 0.45, 0, 0.22)],
    smash: () => [...hammer(0.45), ...anvil(1480, 0.36, 0, 0.35)],
    clink: () => anvil(2349, 0.5, 0, 0.35),
    catch: () => inTurn([1174.66, 1760], 0.07, (p, at) => anvil(p, 0.6, at, 0.6)),
    lost: () => inTurn([622, 494, 330], 0.11, (p, at) => [...hammer(0.6, at), ...anvil(p, 0.6, at, 0.5)]),
    // It rings, flame rolls up, and scraps of iron clang down. The last thing to land is the anvil.
    mine: () => [
      ...blast(0.9),
      ...anvil(620, 0.9, 0.01, 1.6),
      { wave: "noise", from: 320, to: 950, length: 1.2, loud: 0.42, at: 0.06, rise: 0.22, drive: 6, roil: 0.75 },
      ...scraps(9, 0.22, 1, 0.8),
      ...landing(1.2),
    ],
    burst: () => [
      ...smallBlast(0.9),
      ...anvil(830, 0.6, 0.005, 1),
      { wave: "noise", from: 380, to: 1200, length: 0.5, loud: 0.22, at: 0.03, rise: 0.12, drive: 5, roil: 0.75 },
      ...scraps(4, 0.12, 0.5, 0.55),
    ],
  },
  // Water
  ocean: {
    place: () => bubble(420),
    note: () => bubble(760, 0.55),
    link: () => [...bubble(420, 0.8), ...pluck(783.99, 0.7, 0.06)],
    erase: () => [{ wave: "sine", from: 620, to: 260, length: 0.12, loud: 0.4, rise: 0.008 }],
    undo: () => [{ wave: "sine", from: 300, to: 540, length: 0.11, loud: 0.32, rise: 0.008 }],
    wrong: () => [...pluck(277, 0.9), ...pluck(294, 0.9)],
    win: () => [...winning((p, at) => pluck(p, 1, at)), ...[0, 1, 2, 3, 4].flatMap((i) => bubble(520 * 1.15 ** i, 0.4, 0.5 + i * 0.05))],
    open: () => bubble(620, 0.47),
    // A wave runs up the sand.
    sweep: () => [{ wave: "noise", from: 500, to: 1900, length: 0.5, loud: 0.62, rise: 0.14, drive: 2, roil: 0.4 }, ...bubbles(4, 0.1, 0.4, 0.28)],
    slide: () => [{ wave: "noise", from: 500, to: 900, length: 0.13, loud: 0.45, rise: 0.04, roil: 0.4 }, ...bubble(300, 0.9, 0.08)],
    tile: () => pebble(560, 0.6),
    match: () => [...pebble(560, 0.9), ...pebble(750, 0.9, 0.07)],
    // Pebbles in the surf.
    tiles: () => [{ wave: "noise", from: 600, to: 1500, length: 0.8, loud: 0.3, rise: 0.2, drive: 2, roil: 0.5 }, ...mixed((at, loud) => pebble(between(380, 900), loud, at))],
    stone: () => shell(between(1150, 1400)),
    stones: () => handful((at, loud) => shell(between(950, 1700), loud, at)),
    shoot: () => [{ wave: "sine", from: 210, to: 640, length: 0.11, loud: 0.42, rise: 0.01 }, { wave: "noise", from: 700, to: 1500, length: 0.1, loud: 0.3, rise: 0.02 }],
    stick: () => pluck(330, 0.9, 0, 0.4),
    pop: () => rising(3, 300, (p, at) => bubble(p, 1.05, at), 0.036),
    pops: () => rising(8, 300, (p, at) => bubble(p, 1.05, at), 0.036),
    // An oar snaps, and the end of it falls in.
    break: () => [
      ...crack(1100, 1),
      ...wood(330, 0.7, 0.05),
      ...wood(415, 0.5, 0.085),
      { wave: "noise", from: 1900, to: 600, length: 0.24, loud: 0.42, at: 0.2, rise: 0.012, roil: 0.5 },
      ...bubbles(5, 0.24, 0.55, 0.5),
    ],
    thud: () => [{ wave: "sine", from: 190, to: 85, length: 0.24, loud: 0.28, rise: 0.008, drive: 3 }, { wave: "rumble", from: 420, to: 130, length: 0.2, loud: 0.35, rise: 0.01, drive: 3 }, ...bubbles(3, 0.08, 0.26, 0.4)],
    paddle: () => pluck(293.66, 0.72, 0, 0.45),
    tap: () => bubble(500, 0.55),
    // A small splash.
    smash: () => [...bubble(560, 0.6), { wave: "noise", from: 2400, to: 800, length: 0.12, loud: 0.34, rise: 0.008, roil: 0.4 }],
    clink: () => pluck(1174.66, 0.45, 0, 0.35),
    catch: () => inTurn([587.33, 880], 0.07, (p, at) => [...pluck(p, 0.7, at, 0.7), ...bubble(p, 0.35, at)]),
    // It sinks.
    lost: () => [{ wave: "sine", from: 480, to: 130, length: 0.42, loud: 0.27, rise: 0.012, drive: 2 }, ...rising(3, 300, (p, at) => bubble(p, 0.4, 0.26 + at), 0.06)],
    // Under water, so it's muffled. Then the bubbles come up.
    mine: () => [
      ...blast(0.42),
      { wave: "noise", from: 260, to: 620, length: 1.6, loud: 0.55, at: 0.15, rise: 0.35, drive: 7, roil: 0.6 },
      ...bubbles(24, 0.18, 1.7, 0.7),
    ],
    burst: () => [...smallBlast(0.45), ...bubbles(9, 0.08, 0.6, 0.55)],
  },
  // Wood and strings
  sage: {
    place: () => wood(392),
    note: () => wood(660, 0.45),
    link: () => [...wood(392, 0.6), ...string(587.33, 0.8, 0.05, 0.8)],
    erase: () => [...wood(330, 0.7), ...wood(247, 0.7, 0.055)],
    undo: () => [...wood(247, 0.6), ...wood(330, 0.6, 0.055)],
    wrong: () => [...string(233, 0.9, 0, 0.7), ...string(247, 0.9, 0, 0.7)],
    win: () => winning((p, at) => string(p / 2, 1, at, 1.4)),
    open: () => [...wood(830, 0.3, 0, 0.8), { wave: "noise", from: 3000, length: 0.05, loud: 0.17, rise: 0.008 }],
    // Leaves in the wind.
    sweep: () => [{ wave: "noise", from: 2600, to: 4200, length: 0.45, loud: 0.45, rise: 0.12, roil: 0.7 }, ...rising(5, 440, (p, at) => wood(p, 0.25, at), 0.05)],
    slide: () => [{ wave: "noise", from: 900, to: 1300, length: 0.1, loud: 0.4, rise: 0.025, roil: 0.5 }, ...wood(262, 0.9, 0.085, 1.2)],
    tile: () => wood(587.33, 0.5),
    match: () => [...wood(587.33, 0.9), ...wood(783.99, 0.9, 0.07, 1.2)],
    tiles: () => mixed((at, loud) => wood(between(420, 950), loud, at)),
    // A string let go.
    stone: () => seed(between(560, 680)),
    stones: () => handful((at, loud) => seed(between(480, 820), loud, at)),
    shoot: () => [...string(220, 0.8, 0, 0.45), { wave: "noise", from: 900, to: 2400, length: 0.1, loud: 0.3, rise: 0.02 }],
    stick: () => wood(294, 0.75),
    pop: () => rising(3, 523.25, (p, at) => wood(p, 0.6, at)),
    pops: () => rising(8, 523.25, (p, at) => wood(p, 0.6, at)),
    // A crisp stalk, snapped in two.
    break: () => [...crack(2100, 0.9), ...crack(2900, 0.6, 0.075), ...crack(1700, 0.7, 0.11), ...wood(494, 0.5, 0.11), ...splinters(4, 0.14, 0.34, 0.35)],
    thud: () => [...wood(147, 0.75, 0, 1.5), { wave: "rumble", from: 700, to: 130, length: 0.18, loud: 0.42, drive: 2 }],
    paddle: () => wood(262, 0.58, 0, 1.2),
    tap: () => wood(494, 0.36),
    smash: () => [...wood(587.33, 0.42), ...splinters(3, 0.01, 0.09, 0.4)],
    clink: () => wood(1245, 0.45, 0, 0.7),
    catch: () => inTurn([587.33, 880], 0.07, (p, at) => string(p, 0.7, at, 0.7)),
    lost: () => inTurn([392, 311.13, 233.08], 0.11, (p, at) => string(p, 0.85, at, 0.8)),
    // It splinters, and leaves settle after it.
    mine: () => [
      ...blast(0.8),
      ...splinters(13, 0.03, 0.95, 0.8),
      { wave: "noise", from: 3600, to: 2200, length: 1.7, loud: 0.3, at: 0.25, rise: 0.35, roil: 0.85 },
    ],
    burst: () => [...smallBlast(0.8), ...splinters(6, 0.02, 0.4, 0.65)],
  },
};

/** Something giving way all at once. */
function crack(pitch: number, loud: number, at = 0.05): Tone[] {
  return [
    { wave: "hiss", from: pitch * 2, length: 0.014, loud: 0.4 * loud, at, rise: 0.0005 },
    { wave: "noise", from: pitch, to: pitch * 0.6, length: 0.05, loud: 0.9 * loud, at, rise: 0.001, drive: 3 },
  ];
}
function shards(count: number, from: number, to: number, loud: number) {
  return falling(count, from, to, (at, l) => glass(between(1300, 3400), 0.55 * loud * l, at, between(0.35, 1.1)));
}
function scraps(count: number, from: number, to: number, loud: number) {
  return falling(count, from, to, (at, l) => [...hammer(0.35 * loud * l, at), ...anvil(between(1000, 2700), 0.6 * loud * l, at, between(0.3, 0.8))]);
}
/** An anvil coming down from a height, and bouncing twice. */
function landing(at: number) {
  return [[0, 1], [0.2, 0.45], [0.31, 0.22]].flatMap(([after, loud]) => [...hammer(1.3 * loud, at + after), ...anvil(494, 1.1 * loud, at + after, 0.6 + 1.6 * loud)]);
}
function bubbles(count: number, from: number, to: number, loud: number) {
  return falling(count, from, to, (at, l) => bubble(between(190, 720), loud * l, at));
}
function splinters(count: number, from: number, to: number, loud: number) {
  return falling(count, from, to, (at, l) => wood(between(280, 900), 0.8 * loud * l, at, between(0.6, 1.2)));
}
