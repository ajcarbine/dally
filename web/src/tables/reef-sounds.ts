// The reef's sounds: a hand or a wave slapping water, and now and then some drops that land a little way
// off. Under water there's no slap, only the thump of it and bubbles. They're the same in every theme.
// The hollow that a slap leaves rings on the forge's scale, so quick hits sound like a tune here too.
import { between, type Tone } from "../sounds";
import type { Hit, TableSounds } from "./sounds";

const SCALE = [261.63, 293.66, 329.63, 392, 440];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/** Water closing over something: a round note that slides up to its pitch. */
const plop = (pitch: number, loud: number, at = 0, long = 0.12): Tone[] => [{ wave: "sine", from: pitch * 0.82, to: pitch * 1.06, length: long, loud: 0.5 * loud, at, rise: 0.005 }];
/** One drop landing. */
const drop = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch, to: pitch * 1.7, length: 0.055, loud: 0.4 * loud, at, rise: 0.003 },
  { wave: "hiss", from: 4800, length: 0.008, loud: 0.12 * loud, at, rise: 0.001 },
];
/** What a splash threw up, coming down a little way off: fewer and quieter as they go. */
const drops = (count: number, from: number, to: number, loud = 1): Tone[] =>
  Array.from({ length: count }, () => {
    const late = Math.random() ** 1.4;
    return drop(note(5 + Math.floor(between(0, 8))), loud * (1 - 0.6 * late) * between(0.3, 0.8), from + late * (to - from));
  }).flat();
/** Now and then, for what happens too often to always have them. */
const sometimes = (chance: number, parts: () => Tone[]) => (Math.random() < chance ? parts() : []);
const bubbles = (count: number, pitch: number, loud: number, at = 0, apart = 0.045): Tone[] =>
  Array.from({ length: count }, (_, i): Tone => ({ wave: "sine", from: pitch * 1.13 ** i * between(0.95, 1.05), to: pitch * 1.13 ** i * 1.9, length: 0.075, loud: 0.34 * loud, at: at + i * apart * between(0.8, 1.2), rise: 0.006 }));

/**
 * A flat hand on water: the weight of it, and if it's hard, some spray that comes up after. The harder, the
 * louder and brighter. It never starts with a burst of hiss, because that over a thump is a snare drum.
 */
const slap = (hard: number, at = 0, size = 1): Tone[] => [
  { wave: "noise", from: (560 + 480 * hard) / size, to: 240 / size, length: 0.1 * size, loud: 0.34 + 0.4 * hard, at, rise: 0.005, drive: 4 },
  { wave: "rumble", from: 560 / size, to: 120, length: 0.14 * size, loud: 0.45 + 0.35 * hard, at, rise: 0.004, drive: 6 },
  ...(hard > 0.5 ? [{ wave: "noise", from: 1500, to: 800, length: 0.22 + 0.16 * hard, loud: 0.3 * (hard - 0.4), at: at + 0.03, rise: 0.06, roil: 0.6 } as const] : []),
];
/** The same from below. */
const thump = (hard: number, at = 0): Tone[] => [
  { wave: "rumble", from: 380 + 160 * hard, to: 100, length: 0.17, loud: 0.5 + 0.35 * hard, at, rise: 0.004, drive: 7 },
  ...bubbles(2 + Math.round(2 * hard), 240, 0.5, at + 0.03),
];
const hit = ({ under }: Hit, hard: number, at = 0, size = 1) => (under ? thump(hard, at) : slap(hard, at, size));
/** A wave coming in, or going out if it ends lower than it started. */
const wash = (loud: number, length: number, from: number, to: number, at = 0): Tone[] => [
  { wave: "noise", from, to, length, loud: 0.62 * loud, at, rise: length * 0.35, drive: 4, roil: 0.45 },
  { wave: "rumble", from: from * 0.6, to: to * 0.5, length: length * 0.9, loud: 0.45 * loud, at, rise: length * 0.25, drive: 6, roil: 0.4 },
  { wave: "hiss", from: 3600, to: 4600, length: length * 0.7, loud: 0.07 * loud, at: at + length * 0.3, rise: length * 0.25, roil: 0.6 },
];

const made: TableSounds = {
  launch: ({ hard }) => [...slap(0.2 + 0.6 * hard), ...wash(0.4 + 0.5 * hard, 0.25 + 0.2 * hard, 500, 1100 + 900 * hard)],
  // A paddle digging in: as strong as a hit, since it's what the player does, but round, with no hiss.
  // The octave above is for a phone's speaker, which loses the rest.
  flip: ({ which, under }) => {
    const pitch = (which ? 329.63 : 293.66) * (under ? 0.75 : 1);
    return [...plop(pitch, 1.15, 0, 0.13), ...plop(pitch * 2, 0.8, 0, 0.1), { wave: "rumble", from: under ? 320 : 520, to: 130, length: 0.1, loud: 0.7, rise: 0.003, drive: 5 }];
  },
  nudge: () => [...slap(0.7, 0, 1.7), ...wash(0.4, 0.3, 500, 260, 0.04)],
  // Each hit since the ball was last on a flipper is a little higher.
  bumper: (h) => {
    const pitch = note([3, 1, 2, 0][h.which % 4] + Math.min(8, Math.floor(h.run / 2)) + 2);
    return [...hit(h, 0.35 + 0.65 * h.hard), ...plop(pitch, 1, 0.006, 0.2), ...sometimes(0.35, () => drops(2, 0.22, 0.6, 0.8))];
  },
  sling: (h) => [...hit(h, 0.3 + 0.4 * h.hard, 0, 0.8), ...plop(note(2), 0.5, 0.004, 0.1)],
  knock: (h) => [...(h.under ? thump(0.05) : slap(0.12 * h.hard, 0, 0.6)).map((t) => ({ ...t, loud: t.loud * (0.2 + 0.4 * h.hard) }))],
  // A shell opening on a pearl.
  light: (h) => [...hit(h, 0.25 + 0.3 * h.hard, 0, 0.8), ...plop(note(5), 0.6, 0.01), ...(h.high === 1 ? [...drop(note(10), 1, 0.07), ...drop(note(13), 1, 0.15)] : [])],
  drop: (h) => [...hit(h, 0.45 + 0.4 * h.hard, 0, 1.2), ...plop(note(4 - (h.which % 3)), 0.8, 0.006, 0.15)],
  // The tide comes in behind it.
  bank: () => [...[0, 1, 2].flatMap((i) => [...slap(0.6, i * 0.085, 1.2), ...plop(note(2 + i), 0.8, i * 0.085, 0.15)]), ...wash(1.25, 1.7, 320, 1100, 0.2), ...drops(6, 0.9, 1.9)],
  roll: ({ which }) => drop(note(7 + (which % 4)), 0.9),
  set: () => [0, 2, 3, 5].flatMap((n, i) => [...drop(note(n + 7), 1, i * 0.07), ...plop(note(n + 2), 0.5, i * 0.07)]),
  // A paddle wheel.
  spin: ({ which }) => [...slap(0.05, 0, 0.55).map((t) => ({ ...t, loud: t.loud * 0.5 })), ...plop(which ? 880 : 783.99, 0.25, 0, 0.05)],
  lane: () => [...wash(0.45, 0.28, 600, 1700), ...drop(note(8), 0.9, 0.08), ...drop(note(10), 0.9, 0.15)],
  // Down into the wreck, and into the lifebuoy.
  caught: ({ which }) =>
    which
      ? [...slap(0.55), ...plop(note(3), 1, 0.01, 0.2), ...plop(note(5), 0.7, 0.16, 0.16)]
      : [...slap(0.75, 0, 1.5), ...plop(note(0) / 2, 1.4, 0.02, 0.34), ...bubbles(7, 220, 0.8, 0.18, 0.075)],
  thrown: () => [...bubbles(3, 300, 0.7), ...slap(0.5, 0.06)],
  climb: () => [...wash(0.8, 0.5, 420, 1900), ...sometimes(0.5, () => drops(3, 0.3, 0.7))],
  // It breaks. Higher for each ramp in a row.
  ramp: ({ high }) => [...slap(0.8, 0, 1.4), ...wash(0.9, 0.7, 1500, 420, 0.03), ...plop(note(4 + high), 1, 0.01, 0.22), ...drop(note(9 + high), 1, 0.12), ...drops(3, 0.35, 0.9)],
  // Two slaps.
  step: () => [...slap(0.4, 0.16), ...plop(note(5), 1, 0.16, 0.18), ...slap(0.6, 0.29), ...plop(note(7), 1, 0.29, 0.26)],
  // Hauled up, a slap at a time, and then the water running off it. Each treasure starts a little higher.
  job: ({ which }) => [
    ...[0, 0, 2, 3, 5].flatMap((n, i) => {
      const at = 0.3 + [0, 0.12, 0.24, 0.36, 0.52][i];
      return [...slap(0.45 + 0.1 * i, at), ...plop(note(n + 5 + (which % 5)), 1.1, at, 0.2 + 0.04 * i)];
    }),
    ...wash(0.8, 0.9, 1400, 420, 0.86),
    ...drops(9, 0.95, 2),
  ],
  extra: () => [0, 3, 5].flatMap((n, i) => [...plop(note(n + 5), 1, 0.25 + i * 0.13, 0.24), ...drop(note(n + 10), 0.9, 0.27 + i * 0.13)]),
  // The swell lifting it.
  blown: () => [...thump(0.7), ...wash(1.1, 0.7, 260, 1000), ...bubbles(6, 210, 0.9, 0.05, 0.06)],
  hot: () => [...slap(1, 0, 1.6), ...wash(1.2, 1.2, 380, 1300, 0.03), ...[0, 2, 3, 5, 7].flatMap((n, i) => [...slap(0.4, 0.12 + i * 0.09), ...plop(note(n + 5), 1.1, 0.12 + i * 0.09, 0.26)]), ...drops(12, 0.7, 1.9)],
  // Going in is a slap, and coming out is mostly drops.
  splash: ({ which, hard }) => (which ? [...wash(0.25 + 0.4 * hard, 0.16, 700, 1700), ...drops(3, 0.1, 0.5, 0.5 + hard)] : [...slap(0.15 + 0.85 * hard, 0, 1.15), ...bubbles(3, 260, 0.35 + 0.5 * hard, 0.07), ...sometimes(0.5, () => drops(3, 0.25, 0.7))]),
  // There's nothing to chop.
  chop: () => [],
  chopped: () => [],
  cleared: () => [],
  burning: () => drops(Math.ceil(between(0, 3)), 0, 0.25, 0.9),
  cooled: () => [...wash(0.8, 1, 1300, 300), ...drops(3, 0.5, 1.2)],
  returned: () => [...wash(0.7, 0.4, 420, 1400), ...plop(note(3), 0.9, 0.12, 0.16), ...plop(note(5), 0.9, 0.22, 0.2)],
  // It sinks.
  lost: () => [...slap(0.7, 0, 1.5), ...[3, 1, 0].flatMap((n, i) => plop(note(n), 1.1, 0.03 + i * 0.13, 0.24)), ...bubbles(5, 200, 0.7, 0.42, 0.08)],
  over: () => [...slap(0.9, 0, 1.7), ...[5, 3, 2, 0].flatMap((n, i) => plop(note(n), 1.2, 0.04 + i * 0.17, 0.28 + 0.06 * i)), ...wash(1, 1.7, 1100, 240, 0.55), ...drops(6, 1, 2.3)],
};

/** So several at once don't go past full volume. That leaves them a little louder than the forge's. */
const LEVEL = 0.62;
export const reefSounds = Object.fromEntries(
  Object.entries(made).map(([name, parts]) => [name, (hit: Hit) => parts(hit).map((p) => ({ ...p, loud: p.loud * LEVEL }))]),
) as TableSounds;
