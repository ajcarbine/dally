// The forge's sounds, made from the same hammer, anvil, and hot iron as Ember's. They're the same in
// every theme. Everything that rings is on one scale, the one the winning tune is from, so quick
// hits sound like a tune instead of a clatter.
import { anvil, between, hammer, sizzle, type Tone } from "../sounds";
import type { TableSounds } from "./sounds";

const SCALE = [523.25, 587.33, 659.25, 783.99, 880];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/** A blow that rings. The harder it is, the louder, longer, and brighter. */
const ring = (pitch: number, hard: number, at = 0, long = 1): Tone[] => [
  ...hammer(0.24 + 0.42 * hard, at),
  ...anvil(pitch, 0.42 + 0.38 * hard, at, (0.35 + 0.65 * hard) * long),
  ...anvil(pitch * 2, 0.22 * hard, at, 0.4 * long),
];
/** Only the ring of it, for something light. */
const ting = (pitch: number, loud: number, at = 0, long = 0.4) => anvil(pitch, loud, at, long);

/** Sparks snapping, more of them early on. */
const crackle = (count: number, over: number, loud: number, from = 0): Tone[] =>
  Array.from({ length: count }, () => ({
    wave: "noise",
    from: between(1400, 5200),
    length: between(0.008, 0.03),
    loud: loud * between(0.4, 1.3),
    at: from + over * Math.random() ** 1.5,
    rise: 0.0005,
    drive: 3,
  }));
/** Flame, or air from the bellows, rolling up. */
const whoosh = (loud: number, length: number, from = 300, to = 1400, at = 0): Tone[] => [
  { wave: "noise", from, to, length, loud: 0.5 * loud, at, rise: length * 0.28, drive: 4, roil: 0.45 },
  { wave: "rumble", from: from * 0.7, to: from * 1.6, length: length * 0.9, loud: 0.4 * loud, at, rise: length * 0.2, drive: 6, roil: 0.4 },
];
/** Something dropping into water. */
const plunk = (pitch: number, loud: number, at = 0): Tone[] => [{ wave: "sine", from: pitch, to: pitch * 1.8, length: 0.09, loud: 0.4 * loud, at, rise: 0.006 }];

export const forgeSounds: TableSounds = {
  launch: ({ hard }) => [...hammer(0.3 + 0.4 * hard), ...whoosh(0.4 + 0.6 * hard, 0.25 + 0.2 * hard, 420, 1300 + 1200 * hard)],
  // Tongs closing.
  flip: ({ which }) => [...hammer(0.28), ...ting(which ? 659.25 : 587.33, 0.16, 0, 0.14)],
  nudge: () => [...hammer(0.8), ...anvil(220, 0.45, 0, 0.35)],
  // Each hit since the ball was last on a flipper is a little higher.
  bumper: ({ which, hard, run }) => ring(note([3, 1, 2, 0][which % 4] + Math.min(8, Math.floor(run / 2))), hard),
  sling: ({ hard }) => [...hammer(0.45 + 0.3 * hard), ...ting(392, 0.4, 0, 0.2), ...ting(783.99, 0.14, 0.02, 0.2)],
  knock: ({ hard }) => [...hammer(0.05 + 0.2 * hard), ...ting(1174.66, 0.02 + 0.07 * hard, 0, 0.14)],
  // Paper, and the wick catching.
  light: ({ high }) => [
    { wave: "noise", from: 1500, length: 0.03, loud: 0.4, rise: 0.001 },
    ...whoosh(0.22 + 0.38 * high, 0.16 + 0.24 * high, 500, 1800, 0.01),
    ...crackle(3 + Math.round(6 * high), 0.1 + 0.3 * high, 0.3, 0.04),
    ...(high === 1 ? [...ting(1046.5, 0.3, 0.05, 0.9), ...ting(1567.98, 0.3, 0.13, 1.1)] : ting(783.99, 0.2, 0.01, 0.3)),
  ],
  // Iron plates falling over.
  drop: ({ which, hard }) => ring(note(4 - (which % 3)) / 2, 0.35 + 0.4 * hard, 0, 0.5),
  bank: () => [...[2, 1, 0].flatMap((n, i) => ring(note(n) / 2, 0.55, i * 0.075, 0.7)), ...whoosh(0.7, 0.5, 260, 800, 0.24)],
  roll: ({ which }) => ting(note(5 + (which % 5)), 0.3),
  set: () => [0, 2, 3, 5].flatMap((n, i) => ting(note(n + 5), 0.34, i * 0.06, 0.8)),
  spin: ({ which }) => ting(which ? 1760 : 1567.98, 0.16, 0, 0.1),
  lane: () => [...ting(1046.5, 0.3), ...ting(1318.51, 0.3, 0.06, 0.6)],
  // The furnace roars, and the barrel hisses.
  caught: ({ which }) =>
    which
      ? [...plunk(180, 1), ...sizzle(0.9, 0.03, 0.75), ...sizzle(0.4, 0.3, 0.7), ...[260, 340, 300].flatMap((p, i) => plunk(p, 0.4, 0.2 + i * 0.13))]
      : [...hammer(0.6), ...whoosh(1, 0.7, 240, 900, 0.02), ...crackle(14, 0.7, 0.4, 0.05)],
  thrown: ({ which }) => (which ? [...plunk(240, 0.7), ...hammer(0.35, 0.02)] : [...hammer(0.6), ...whoosh(0.7, 0.3, 500, 2000)]),
  // The ties go by under it.
  climb: () => Array.from({ length: 8 }, (_, i) => ting(note(i), 0.17 + 0.02 * i, i * 0.055, 0.2)).flat(),
  // Higher for each ramp in a row.
  ramp: ({ high }) => [...ring(note(3 + high), 0.6), ...ting(note(5 + high), 0.36, 0.09, 1)],
  // The smith's two taps.
  step: () => [...ring(1046.5, 0.35, 0.16, 0.6), ...ring(1318.51, 0.55, 0.28, 0.9)],
  // Hammered out, and then it's done. Each piece starts a little higher.
  job: ({ which }) => [
    ...[0, 0, 2, 3, 5].flatMap((n, i) => ring(note(n + (which % 5)), 0.5 + 0.08 * i, 0.3 + [0, 0.12, 0.24, 0.36, 0.52][i], 0.8 + 0.12 * i)),
    ...crackle(10, 0.6, 0.3, 0.84),
  ],
  // A bell for the next ball.
  extra: () => [...ting(1046.5, 0.5, 0.25, 2.2), ...ting(1046.5, 0.5, 0.6, 2.8)],
  // The bellows.
  blown: () => [...whoosh(1.5, 0.75, 260, 1500), ...crackle(8, 0.5, 0.3, 0.15)],
  hot: () => [...whoosh(1.4, 1.1, 220, 1300), ...[0, 2, 3, 5, 7].flatMap((n, i) => ring(note(n), 0.55, 0.12 + i * 0.085, 1.2)), ...crackle(26, 1.5, 0.45, 0.2)],
  // There's no water deep enough.
  splash: () => [],
  // And nothing to chop.
  chop: () => [],
  chopped: () => [],
  cleared: () => [],
  burning: () => crackle(Math.ceil(between(0, 4)), 0.14, 0.24),
  cooled: () => [...sizzle(0.8, 0, 1), ...ting(523.25, 0.2, 0, 0.6)],
  returned: () => [...whoosh(0.6, 0.35, 400, 1500), ...ting(783.99, 0.3, 0.1, 0.5), ...ting(1046.5, 0.3, 0.18, 0.7)],
  lost: () => [659.25, 523.25, 392].flatMap((p, i) => ring(p / 2, 0.5, i * 0.13, 0.9)),
  // The fire's put out.
  over: () => [...[659.25, 523.25, 392, 261.63].flatMap((p, i) => ring(p / 2, 0.55, i * 0.17, 1 + 0.5 * i)), ...sizzle(0.7, 0.6, 1.5)],
};
