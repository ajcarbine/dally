// The fair's sounds: kazoos, a clown's horn, slide whistles, rubber ducks, balloons, a drumroll and a cannon,
// and the clicker on a prize wheel. They're the same in every theme. The kazoos and the music box are on the
// forge's scale, so quick hits sound like a tune here too. Nothing is made of a swell of noise: that's the reef's.
import { between, type Tone } from "../sounds";
import type { TableSounds } from "./sounds";

const SCALE = [261.63, 293.66, 329.63, 392, 440];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/** A steady tone. One part fades as another swells, since any one of them starts to fade as soon as it's loudest. */
const held = (wave: OscillatorType, from: number, to: number, length: number, loud: number, at: number, roil?: number): Tone[] => [
  { wave, from, to, length, loud, at, rise: 0.012, roil },
  { wave, from, to, length, loud: 0.85 * loud, at, rise: 0.6 * length, roil },
];
/**
 * Someone humming into a kazoo: it scoops up to the note, and the skin buzzes. Two buzzes that are almost the
 * same beat against each other, and the flutter keeps it from sounding like a machine.
 */
const kazoo = (pitch: number, length: number, loud: number, at = 0, to = pitch): Tone[] => {
  const scoop = Math.min(0.045, 0.3 * length);
  return [
    { wave: "sawtooth", from: pitch * 0.86, to: pitch, length: scoop * 1.6, loud: 0.17 * loud, at, rise: 0.008 },
    ...held("sawtooth", pitch, to, length - scoop, 0.185 * loud, at + scoop, 0.3),
    ...held("square", pitch * 1.009, to * 1.009, length - scoop, 0.085 * loud, at + scoop, 0.45),
    { wave: "sine", from: pitch * 2, to: to * 2, length: length - scoop, loud: 0.12 * loud, at: at + scoop, rise: 0.02 },
  ];
};
/** Several of them, not quite together. */
const kazoos = (pitches: number[], length: number, loud: number, at = 0) => pitches.flatMap((p, i) => kazoo(p * between(0.994, 1.006), length, (loud / Math.sqrt(pitches.length)) * 1.1, at + 0.012 * i));
/** A rubber bulb being squeezed: a honk that sags, and a shorter one, higher, as it fills again. */
const honk = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sawtooth", from: pitch * 0.7, to: pitch * 1.08, length: 0.05, loud: 0.16 * loud, at, rise: 0.006 },
  ...held("sawtooth", pitch * 1.06, pitch * 0.94, 0.19 * long, 0.26 * loud, at + 0.025),
  ...held("square", pitch * 2.02, pitch * 1.84, 0.17 * long, 0.1 * loud, at + 0.025),
  { wave: "square", from: pitch * 3, to: pitch * 2.8, length: 0.12 * long, loud: 0.05 * loud, at: at + 0.025 },
  { wave: "sawtooth", from: pitch * 1.3, to: pitch * 1.52, length: 0.09 * long, loud: 0.13 * loud, at: at + 0.24 * long, rise: 0.02 },
];
/** A slide whistle, which is nearly a pure tone, and never stays on one. */
const slide = (from: number, to: number, length: number, loud: number, at = 0): Tone[] => [
  ...held("sine", from, to, length, 0.29 * loud, at),
  { wave: "sine", from: from * 2.01, to: to * 2.01, length, loud: 0.05 * loud, at, rise: 0.4 * length },
  { wave: "triangle", from: from * 3, to: to * 3, length: 0.7 * length, loud: 0.022 * loud, at, rise: 0.05 },
];
/** A rubber band that's been let go of. It's sharp for a moment, while it's stretched. */
const twang = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "triangle", from: pitch * 1.3, to: pitch, length: 0.19 * long, loud: 0.5 * loud, at, rise: 0.003, drive: 5 },
  { wave: "sine", from: pitch * 2.55, to: pitch * 2.02, length: 0.11 * long, loud: 0.26 * loud, at, rise: 0.003 },
  { wave: "sine", from: pitch * 3.9, to: pitch * 3.05, length: 0.05 * long, loud: 0.11 * loud, at, rise: 0.002 },
];
/** A rubber bumper taking a knock. */
const bonk = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch * 1.5, to: pitch * 0.8, length: 0.11, loud: 0.5 * loud, at, rise: 0.003, drive: 4 },
  { wave: "triangle", from: pitch * 2.9, to: pitch * 2.1, length: 0.04, loud: 0.22 * loud, at, rise: 0.002 },
];
/** A rubber duck: in, and out again. */
const squeak = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "triangle", from: pitch * 0.72, to: pitch * 1.25, length: 0.07, loud: 0.42 * loud, at, rise: 0.008 },
  { wave: "sine", from: pitch * 1.45, to: pitch * 2.5, length: 0.06, loud: 0.1 * loud, at, rise: 0.008 },
  { wave: "triangle", from: pitch * 1.18, to: pitch * 0.8, length: 0.085, loud: 0.32 * loud, at: at + 0.075, rise: 0.01 },
];
/** A glass bottle against another. It's hollow, so there's a low tone under the clink. */
const bottle = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch * 2.76, length: 0.13, loud: 0.17 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 4.1, length: 0.07, loud: 0.1 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 0.52, to: pitch * 0.5, length: 0.1, loud: 0.3 * loud, at, rise: 0.003 },
];
/** A tooth of a music box. */
const box = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch, length: 0.55 * long, loud: 0.24 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 4.02, length: 0.14 * long, loud: 0.08 * loud, at, rise: 0.001 },
  { wave: "triangle", from: pitch * 2, length: 0.2 * long, loud: 0.05 * loud, at, rise: 0.001 },
];
const tune = (notes: number[], apart: number, loud: number, at = 0, long = 1) => notes.flatMap((n, i) => box(note(n), loud, at + i * apart, long));
/** A spring that's been let go: it goes back and forth around its note, less each time. */
const boing = (pitch: number, loud: number, at = 0, swings = 9): Tone[] =>
  Array.from({ length: swings }, (_, i): Tone[] => {
    const wide = 0.42 * 0.78 ** i;
    const [from, to] = i % 2 ? [1 + wide, 1 - wide * 0.8] : [1 - wide, 1 + wide * 0.8];
    const part = { length: 0.085, at: at + 0.052 * i, rise: 0.016 };
    return [
      { wave: "triangle", from: pitch * from, to: pitch * to, loud: 0.42 * loud * 0.84 ** i, drive: 4, ...part },
      { wave: "sine", from: pitch * 3 * from, to: pitch * 3 * to, loud: 0.11 * loud * 0.8 ** i, ...part },
    ];
  }).flat();
/** A clicker against the pegs of a prize wheel. */
const click = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "triangle", from: pitch * 1.2, to: pitch * 0.75, length: 0.022, loud: 0.32 * loud, at, rise: 0.0008 },
  { wave: "sine", from: pitch * 2.3, length: 0.011, loud: 0.13 * loud, at, rise: 0.0005 },
];
/** One stroke on a drum. A drum's skin has tones that don't line up. */
const drum = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch * 1.2, to: pitch * 0.95, length: 0.13, loud: 0.34 * loud, at, rise: 0.002, drive: 3 },
  { wave: "sine", from: pitch * 1.59, length: 0.08, loud: 0.17 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.3, length: 0.045, loud: 0.1 * loud, at, rise: 0.001 },
];
/** Quicker and louder, until something happens. */
const drumroll = (length: number, loud: number, at = 0): Tone[] => {
  const strokes = Math.round(length * 21);
  return Array.from({ length: strokes }, (_, i) => drum(between(168, 182), loud * (0.3 + (0.7 * i) / strokes) * (i % 2 ? 0.85 : 1), at + length * (i / strokes) ** 0.93)).flat();
};

const made: TableSounds = {
  // Farther back is a longer slide.
  launch: ({ hard }) => [...twang(150 + 40 * hard, 0.7 + 0.3 * hard), ...slide(380, 750 + 900 * hard, 0.2 + 0.28 * hard, 0.75 + 0.4 * hard, 0.03)],
  // A rubber band: strong, since it's what the player does, and round, since it's heard most.
  flip: ({ which }) => twang(which ? 220 : 196, 1.15),
  nudge: () => [...bonk(120, 1.2), ...bottle(520, 0.5, 0.05), ...bottle(610, 0.4, 0.11)],
  // A bump, and a toot. Each hit since the ball was last on a flipper is a little higher.
  bumper: ({ which, hard, run }) => [...bonk(165 + 12 * (which % 4), 0.85 + 0.35 * hard), ...kazoo(note([2, 0, 3, 1][which % 4] + Math.min(7, Math.floor(run / 2))), 0.1 + 0.05 * hard, 0.45 + 0.25 * hard, 0.015)],
  sling: ({ hard }) => twang(330, 0.6 + 0.35 * hard, 0, 0.7),
  knock: ({ hard }) => bonk(300, 0.15 + 0.4 * hard),
  // A breath into a balloon stretches it. A full one is tied off with a squeak.
  light: ({ high }) => [
    { wave: "triangle", from: 240 + 130 * high, to: 420 + 230 * high, length: 0.13, loud: 0.4, rise: 0.03, drive: 3 },
    { wave: "sine", from: 900, to: 1240, length: 0.07, loud: 0.1, at: 0.05, rise: 0.02 },
    ...(high === 1 ? [...squeak(1250, 0.5, 0.13), ...tune([10, 12], 0.08, 0.95, 0.17)] : []),
  ],
  // A duck, or a bottle.
  drop: ({ which, hard }) => (which < 4 ? squeak(980 + 70 * which, 0.9 + 0.3 * hard) : bottle(760 + 90 * (which - 4), 1 + 0.4 * hard)),
  // All of them, and the bell that says there's a winner.
  bank: ({ which }) => [
    ...[0, 0.06, 0.13, 0.19].flatMap((at, i) => (which < 4 ? squeak(900 + 130 * i, 0.75, at) : bottle(700 + 130 * ((i * 3) % 4), 0.95, at))),
    ...[0.3, 0.42, 0.54].flatMap((at) => [...box(note(13), 0.85, at, 0.7), ...box(note(13) * 1.5, 0.45, at, 0.5)]),
  ],
  roll: ({ which }) => box(note(7 + (which % 4)), 0.8, 0, 0.6),
  set: () => tune([7, 8, 10, 12], 0.075, 0.95),
  spin: ({ which }) => click(which ? 540 : 470, 0.85),
  lane: () => slide(620, 1180, 0.16, 0.85),
  // Into the horn, which honks. Or into the cannon, to a drumroll.
  caught: ({ which }) => (which ? [...bonk(140, 0.7), ...drumroll(0.8, 0.95, 0.06)] : [...honk(311, 1.15), ...honk(311, 1.05, 0.36)]),
  thrown: ({ which }) =>
    which
      ? [
          { wave: "sine", from: 165, to: 42, length: 0.34, loud: 0.55, rise: 0.003, drive: 10 },
          { wave: "rumble", from: 520, to: 90, length: 0.24, loud: 0.3, rise: 0.004, drive: 6, roil: 0.4 },
          ...slide(520, 1750, 0.42, 0.95, 0.06),
        ]
      : honk(392, 1, 0, 0.7),
  // The chain that pulls the cars up the first hill.
  climb: () => Array.from({ length: 9 }, (_, i) => [...click(330 + 24 * i, 1.25, 0.062 * i), ...bonk(190 + 12 * i, 0.42, 0.062 * i)]).flat(),
  // And over the top. Higher for each ramp in a row.
  ramp: ({ high }) => [...slide(note(5 + high), note(8 + high), 0.16, 0.8), ...slide(note(8 + high), note(3 + high), 0.34, 0.95, 0.16)],
  step: () => [...kazoo(note(3), 0.1, 0.95), ...kazoos([note(5), note(7)], 0.24, 1.05, 0.12)],
  // A fanfare, from everyone who has one.
  job: () => [
    ...[0, 0.13, 0.26].flatMap((at) => kazoos([note(3), note(5)], 0.1, 0.95, at)),
    ...kazoos([note(5), note(7), note(8)], 0.55, 1.2, 0.4),
    ...drum(150, 0.9, 0.4),
    ...tune([10, 12, 13, 15], 0.07, 0.8, 0.5),
  ],
  extra: () => [...honk(311, 0.9), ...tune([10, 12, 13, 15, 17], 0.08, 0.9, 0.3), ...honk(392, 0.9, 0.72)],
  // Jack's out of his box.
  blown: () => boing(215, 1.05),
  hot: () => [
    ...[0, 0.11, 0.22, 0.33].flatMap((at, i) => [...kazoo(note(3 + i), 0.11, 0.9, at), ...drum(150 + 10 * i, 0.7, at)]),
    ...kazoos([note(5), note(7), note(8)], 0.6, 1.15, 0.46),
    ...drum(140, 1, 0.46),
    ...tune([10, 12, 13, 15, 13, 15, 17], 0.075, 0.7, 0.5),
  ],
  // Popcorn.
  burning: () => (Math.random() < 0.5 ? Array.from({ length: 2 }, () => ({ wave: "sine", from: between(420, 620), to: between(900, 1250), length: 0.026, loud: 0.13, at: between(0, 0.3), rise: 0.002 }) satisfies Tone) : []),
  // All the air goes out of one.
  cooled: () => [
    ...held("sawtooth", 470, 130, 0.62, 0.2, 0, 0.75),
    ...held("square", 476, 128, 0.62, 0.09, 0, 0.85),
  ],
  returned: () => [...boing(250, 0.85, 0, 6), ...slide(500, 1300, 0.24, 0.8, 0.24)],
  lost: () => slide(1150, 230, 0.62, 1.1),
  // Nobody won this one.
  over: () => [
    ...[3, 2, 1].flatMap((n, i) => kazoo(note(n), 0.25, 1, 0.31 * i, note(n) * 0.95)),
    ...kazoos([note(0), note(0) * 1.2], 0.95, 1.15, 0.93),
    ...drum(110, 0.9, 0.93),
  ],
  // Onto a pinwheel.
  ride: () => [...bonk(210, 0.6), ...slide(440, 780, 0.17, 0.75, 0.02)],
  // Higher each time around.
  around: ({ high }) => tune([5 + 2 * high, 7 + 2 * high], 0.07, 1, 0, 0.8),
  flung: () => [...twang(260, 0.7), ...slide(700, 1650, 0.24, 0.85, 0.02)],
  // Quieter as it slows down.
  tick: ({ hard, which }) => click((which ? 860 : 690) * (0.9 + 0.25 * hard), 0.25 + 0.6 * hard),
};

/** So several at once don't go past full volume, and it's as loud as the other tables. */
const LEVEL = 0.8;
export const fairSounds = Object.fromEntries(Object.entries(made).map(([name, parts]) => [name, (hit) => parts(hit).map((p) => ({ ...p, loud: p.loud * LEVEL }))])) as TableSounds;
