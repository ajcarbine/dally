// The mine's sounds: a pick on rock, hollow knocks on a geode, a cart on its rails, stones turning in a
// tumbler, a muffled blast, and crystals that ring, all in a cave that echoes. They're the same in every
// theme. What rings is on the forge's scale, so quick hits sound like a tune here too. Rock never is.
import { between, type Tone } from "../sounds";
import type { TableSounds } from "./sounds";

const SCALE = [523.25, 587.33, 659.25, 783.99, 880];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/** How long a sound takes to come back from the far wall of the cave. */
const FAR = 0.21;
/** The same again from across the cave, and again from farther off. Only the lower part of it makes it back. */
const echo = (parts: Tone[], loud = 0.3, times = 2): Tone[] => [
  ...parts,
  ...Array.from({ length: times }, (_, i) =>
    parts
      .filter((p) => p.from < 2600 / (i + 1))
      .map((p) => ({ ...p, loud: p.loud * loud ** (i + 1), at: (p.at ?? 0) + FAR * (i + 1) * (1 + 0.06 * i), rise: 0.004 + 0.006 * (i + 1) })),
  ).flat(),
];

/** One grain of rock: a click with a pitch of its own, and no hiss in it. */
const chip = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch * 1.15, to: pitch * 0.85, length: 0.022, loud: 0.34 * loud, at, rise: 0.0008 },
  { wave: "sine", from: pitch * 2.37, length: 0.01, loud: 0.15 * loud, at, rise: 0.0005 },
];
/** Bits of rock coming down, fewer as it goes. */
const pebbles = (count: number, over: number, loud: number, at = 0): Tone[] =>
  Array.from({ length: count }, (_, i) => chip(between(620, 1900), loud * between(0.35, 1) * (1 - (0.6 * i) / count), at + over * ((i + Math.random() * 0.8) / count) ** 1.5)).flat();
/**
 * The point of a pick going into rock: dry, and over at once. The rock's tones don't line up, so it has no
 * note, and only the steel of the pick rings, very briefly.
 */
const pick = (loud: number, at = 0, high = 1): Tone[] => [
  ...([[437, 0.5, 0.05], [731, 0.44, 0.038], [1223, 0.36, 0.026], [1987, 0.22, 0.017]] as const).map(
    ([from, l, length]): Tone => ({ wave: "sine", from: from * high * between(0.97, 1.03), to: from * high * 0.88, length, loud: l * loud, at, rise: 0.0008 }),
  ),
  { wave: "sine", from: 3270 * between(0.98, 1.02), length: 0.085, loud: 0.075 * loud, at, rise: 0.0008 },
  { wave: "sine", from: 4710, length: 0.05, loud: 0.04 * loud, at, rise: 0.0008 },
];
/**
 * Something hollow being struck. What's closed at one end only has the odd overtones, and that's what the ear
 * takes for hollow. It sags a little, as anything big does.
 */
const hollow = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch * 1.12, to: pitch * 0.94, length: 0.17 * long, loud: 0.42 * loud, at, rise: 0.0025, drive: 4 },
  { wave: "sine", from: pitch * 3.06, to: pitch * 2.9, length: 0.08 * long, loud: 0.34 * loud, at, rise: 0.0015 },
  { wave: "sine", from: pitch * 5.1, to: pitch * 4.9, length: 0.032 * long, loud: 0.15 * loud, at, rise: 0.001 },
];
/** A crystal ringing. Two tones that are almost the same beat against each other, so it shimmers. */
const crystal = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch, length: 0.75 * long, loud: 0.2 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 1.0065, length: 0.7 * long, loud: 0.16 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.93, length: 0.24 * long, loud: 0.07 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 5.2, length: 0.07 * long, loud: 0.035 * loud, at, rise: 0.001 },
];
/** Rock splitting: a run of sharp cracks, closer together as it gives. */
const split = (count: number, over: number, loud: number, at = 0): Tone[] =>
  Array.from({ length: count }, (_, i) => {
    const when = at + over * (1 - (1 - i / count) ** 1.7);
    const pitch = between(300, 820);
    return [...chip(pitch * 2, loud * between(0.6, 1.1), when), { wave: "triangle", from: pitch, to: pitch * 0.6, length: 0.03, loud: 0.3 * loud, at: when, rise: 0.001, drive: 8 } satisfies Tone];
  }).flat();
/** The wheels of a cart going over a joint in the rails. */
const joint = (loud: number, at = 0): Tone[] =>
  [0, 0.042].flatMap((late, i): Tone[] => [
    { wave: "sine", from: 612 - 60 * i, length: 0.06, loud: 0.3 * loud, at: at + late, rise: 0.001 },
    { wave: "sine", from: 1571 - 120 * i, length: 0.045, loud: 0.13 * loud, at: at + late, rise: 0.001 },
    { wave: "sine", from: 148, to: 120, length: 0.07, loud: 0.4 * loud, at: at + late, rise: 0.002, drive: 6 },
  ]);
/** A cart rolling, over this many joints. They're closer together as it picks up speed, if `faster` is under 1. */
const cart = (joints: number, apart: number, faster: number, loud: number, at = 0): Tone[] => {
  let when = at;
  return Array.from({ length: joints }, (_, i) => {
    const one = joint(loud * (0.75 + (0.25 * i) / joints), when);
    when += apart * faster ** i;
    return one;
  }).flat();
};
/** Stones going around in a tumbler: each turn lifts them, and drops them in a heap. */
const tumble = (turns: number, loud: number, at = 0, apart = 0.14): Tone[] =>
  Array.from({ length: turns }, (_, i) => [
    ...hollow(132, 0.36 * loud, at + i * apart, 0.6),
    ...Array.from({ length: 5 }, () => chip(between(420, 1150), loud * between(0.4, 0.9), at + i * apart + between(0, apart * 0.55))).flat(),
  ]).flat();
/** A charge going off, a long way in. It's felt more than heard, and then the rock comes down. */
const blast = (loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: 118, to: 38, length: 0.42 * long, loud: 0.5 * loud, at, rise: 0.004, drive: 11 },
  { wave: "rumble", from: 420, to: 70, length: 0.5 * long, loud: 0.42 * loud, at, rise: 0.006, drive: 8, roil: 0.5 },
  { wave: "sine", from: 84, to: 36, length: 0.4 * long, loud: 0.2 * loud, at: at + 1.5 * FAR, rise: 0.05, drive: 9 },
  ...pebbles(Math.round(14 * long), 0.8 * long, 1.6 * loud, at + 0.16),
];
/** The pawl on a winch. */
const pawl = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "triangle", from: pitch, to: pitch * 0.8, length: 0.018, loud: 0.3 * loud, at, rise: 0.0008 },
  { wave: "sine", from: pitch * 3.3, length: 0.012, loud: 0.1 * loud, at, rise: 0.0005 },
];
/** Crystals, one after another. */
const ringing = (notes: number[], apart: number, loud: number, at = 0, long = 1) => notes.flatMap((n, i) => crystal(note(n), loud, at + i * apart, long));

const made: TableSounds = {
  // A shove, and the cart goes off down the line.
  launch: ({ hard }) => [...hollow(150, 0.5 + 0.4 * hard), ...cart(2 + Math.round(3 * hard), 0.16 - 0.06 * hard, 0.82, 0.6 + 0.5 * hard, 0.05)],
  // A knock on a hollow prop: as strong as a hit, since it's what the player does, and round, since it's heard most.
  flip: ({ which }) => [...hollow(which ? 272 : 240, 1.15, 0, 0.9), { wave: "sine", from: which ? 800 : 706, length: 0.13, loud: 0.34, rise: 0.002 }],
  nudge: () => [...hollow(122, 1.45, 0, 1.2), ...pebbles(5, 0.3, 1.2, 0.05)],
  // A pick, and what it strikes rings. Each hit since the ball was last on a flipper is a little higher.
  bumper: ({ which, hard, run }) => {
    const ring = crystal(note([3, 1, 2, 0][which % 4] + Math.min(8, Math.floor(run / 2)) + 2), 0.75 + 0.45 * hard, 0.004, 0.32 + 0.3 * hard);
    return [...pick(1 + 0.45 * hard), ...(hard > 0.55 ? echo(ring, 0.3, 1) : ring)];
  },
  sling: ({ hard }) => [...pick(0.55 + 0.35 * hard, 0, 1.35), ...crystal(note(1), 0.75, 0.002, 0.2)],
  knock: ({ hard }) => chip(880, 0.3 + 0.9 * hard),
  // Chipped out of the rock. Once it's free, it rings.
  light: ({ high }) => [...pick(0.65 + 0.2 * high, 0, 1.2), ...pebbles(3, 0.1, 0.7, 0.03), ...(high === 1 ? echo(ringing([10, 12], 0.08, 1.25, 0.05, 1), 0.35, 2) : crystal(note(6), 0.4, 0.01, 0.25))],
  // A stick of dynamite, knocked into its hole.
  drop: ({ which, hard }) => [...hollow(262 - 22 * (which % 3), 0.75 + 0.35 * hard, 0, 0.6), ...pebbles(3, 0.1, 0.9, 0.03)],
  bank: () => [...pawl(700, 1), ...pawl(620, 1, 0.07), ...blast(1.1, 0.16)],
  roll: ({ which }) => crystal(note(8 + (which % 4)), 0.5, 0, 0.3),
  set: () => echo(ringing([8, 10, 11, 13], 0.065, 0.7, 0, 0.7), 0.3, 1),
  spin: ({ which }) => pawl(which ? 560 : 500, 1),
  lane: () => echo(ringing([7, 9], 0.08, 0.85, 0, 0.6), 0.3, 1),
  // Down the shaft, off one side and then the other. Or into the tumbler, which turns.
  caught: ({ which }) => (which ? [...hollow(165, 0.9), ...tumble(5, 1, 0.09)] : [0, 0.13, 0.245, 0.345, 0.43].flatMap((at, i) => hollow(300 - 34 * i, 0.95 * 0.78 ** i, at, 0.8))),
  // Up in the bucket, and out. Or out of the tumbler, polished.
  thrown: ({ which }) => (which ? [...hollow(210, 0.9), ...crystal(note(9), 1, 0.03, 0.7)] : [...pawl(480, 1), ...pawl(540, 1, 0.045), ...pawl(610, 1, 0.085), ...hollow(240, 0.95, 0.12)]),
  // The cart's pulled up the hill.
  climb: () => cart(6, 0.125, 0.9, 1),
  // Higher for each ramp in a row.
  ramp: ({ high }) => [...joint(0.9), ...echo([...crystal(note(5 + high), 1.1, 0, 0.9), ...crystal(note(7 + high), 1, 0.09, 1.1)], 0.3, 1)],
  // Two strokes of the pick.
  step: () => [...pick(1, 0.14), ...pebbles(2, 0.06, 0.6, 0.18), ...pick(1.15, 0.31, 1.06), ...crystal(note(10), 0.9, 0.315, 0.9)],
  // Around in the tumbler, and out comes a stone that shines.
  job: () => [...tumble(4, 1, 0.25, 0.125), ...echo(ringing([5, 7, 8, 10, 12], 0.09, 1, 0.82, 1.5), 0.35, 2)],
  extra: () => echo([...crystal(note(8), 1.2, 0.25, 1.6), ...crystal(note(10), 1.2, 0.25, 1.6), ...crystal(note(13), 1.2, 0.5, 2)], 0.35, 2),
  blown: () => blast(1.1, 0, 0.8),
  // Every crystal in the cave, one setting off the next.
  hot: () => [...hollow(131, 0.8, 0, 2), ...echo(ringing([0, 2, 3, 5, 7, 8, 10, 12, 13], 0.075, 0.85, 0.06, 1.8), 0.35, 2)],
  // The first is a knock on something whole. It sounds hollower the nearer it is to opening, and breaks up more.
  crack: ({ high, hard }) => echo([...pick(0.7 + 0.3 * hard, 0, 0.8), ...hollow(215 + 120 * high, 0.9 + 0.25 * hard, 0.002, 1.1), ...split(3 + Math.round(6 * high), 0.05 + 0.1 * high, 0.55 + 0.4 * high, 0.035)], 0.26, 1),
  // It comes apart, both halves land, and everything inside rings.
  open: () => [
    ...hollow(335, 1),
    ...split(14, 0.36, 1.1, 0.02),
    ...hollow(150, 1.2, 0.4, 1.2),
    ...hollow(122, 1.1, 0.475, 1.4),
    ...pebbles(8, 0.4, 0.8, 0.44),
    ...echo(ringing([5, 8, 10, 12, 13, 15], 0.055, 1, 0.43, 1.9), 0.4, 3),
  ],
  // Struck on the inside, where it's all crystal.
  crystal: ({ hard, run }) => echo(ringing([5 + (run % 5), 8 + (run % 5)], 0.03, 0.95 + 0.4 * hard, 0, 0.8), 0.3, 1),
  // A stone rolling out, over the edge.
  emerge: () => [...[0, 0.05, 0.095, 0.135].flatMap((at, i) => chip(520 + 90 * i, 1.3, at)), ...hollow(250, 0.8, 0.17, 0.7), ...crystal(note(11), 0.8, 0.17, 0.6)],
  // Down the shaft, and there are others to watch.
  gone: () => echo(hollow(170, 0.75), 0.45, 2),
  // Two steel balls.
  clack: ({ hard }) => [
    { wave: "sine", from: 2290, length: 0.045, loud: 0.1 + 0.3 * hard, rise: 0.0006 },
    { wave: "sine", from: 3870, length: 0.025, loud: 0.06 + 0.16 * hard, rise: 0.0005 },
    { wave: "sine", from: 1130, to: 980, length: 0.018, loud: 0.12 + 0.35 * hard, rise: 0.0006 },
  ],
  // Now and then, one of them rings by itself.
  burning: () => (Math.random() < 0.4 ? crystal(note(Math.floor(between(8, 15))), 0.35, between(0, 0.2), 0.9) : []),
  // They go quiet, the high ones first.
  cooled: () => ringing([12, 10, 8, 7, 5, 3], 0.11, 0.7, 0, 1),
  // Wound back up to the top.
  returned: () => [...[0, 1, 2, 3, 4, 5].flatMap((i) => pawl(440 + 50 * i, 1.1, 0.05 * i)), ...hollow(230, 0.95, 0.32), ...crystal(note(8), 0.9, 0.33, 0.8), ...crystal(note(10), 0.9, 0.41, 1)],
  // All the way down.
  lost: () => [0, 0.17, 0.32, 0.45].flatMap((at, i) => hollow(232 - 38 * i, 1.15 * 0.8 ** i, at, 1.2)),
  // The last charge of the day, and the cave goes quiet.
  over: () => [...blast(1.2, 0, 1.5), ...ringing([8, 7, 5, 3], 0.24, 0.9, 0.55, 1.8), ...hollow(98, 0.9, 1.55, 2.2)],
};

/** So several at once don't go past full volume, and it's as loud as the other tables. */
const LEVEL = 0.74;
export const mineSounds = Object.fromEntries(Object.entries(made).map(([name, parts]) => [name, (hit) => parts(hit).map((p) => ({ ...p, loud: p.loud * LEVEL }))])) as TableSounds;
