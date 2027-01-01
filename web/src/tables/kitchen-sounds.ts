// The kitchen's sounds: a knife going through crisp greens to a wooden cutting board, wooden spoons on
// pans, and a pot that simmers. They're the same in every theme. What's wooden or rings is on the forge's
// scale, so quick hits sound like a tune here too.
import { between, type Tone } from "../sounds";
import type { TableSounds } from "./sounds";

const SCALE = [261.63, 293.66, 329.63, 392, 440];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/** Something meeting the cutting board: a round knock, with the hollow of thick wood under it. */
const board = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch * 1.06, to: pitch, length: 0.15 * long, loud: 0.5 * loud, at, rise: 0.003 },
  { wave: "sine", from: pitch * 2.76, length: 0.065 * long, loud: 0.2 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 5.4, length: 0.025, loud: 0.07 * loud, at, rise: 0.001 },
  { wave: "rumble", from: 430, to: 130, length: 0.09 * long, loud: 0.42 * loud, at, rise: 0.003, drive: 5 },
];
/** A wooden spoon tapping something. */
const tap = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch, length: 0.07, loud: 0.42 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.76, length: 0.028, loud: 0.13 * loud, at, rise: 0.001 },
];
/**
 * Crisp greens giving way: a lot of little snaps, each at a pitch of its own. One burst of hiss would be
 * simpler, but over the knock of the board that's a snare drum.
 */
const crunch = (loud: number, at = 0, over = 0.04, count = 8): Tone[] =>
  Array.from({ length: count }, (_, i) => ({
    wave: "noise",
    from: between(1300, 3600),
    length: between(0.007, 0.018),
    loud: loud * between(0.35, 0.9),
    at: at + (over * (i + Math.random())) / count,
    rise: 0.001,
    drive: 3,
  }));
/** How long the knife is in the greens before it meets the board. They've stopped snapping by then. */
const THROUGH = 0.045;
const chop = (pitch: number, hard: number, at = 0): Tone[] => [...crunch(0.3 + 0.35 * hard, at), ...board(pitch, 0.6 + 0.4 * hard, at + THROUGH)];

/** A wooden spoon on a pan. Iron this thick hums more than it rings. */
const pan = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  ...tap(pitch * 2, 0.5 * loud, at),
  { wave: "sine", from: pitch, length: 0.34 * long, loud: 0.4 * loud, at, rise: 0.003 },
  { wave: "sine", from: pitch * 2.32, length: 0.2 * long, loud: 0.11 * loud, at, rise: 0.003 },
  { wave: "sine", from: pitch * 3.87, length: 0.1 * long, loud: 0.05 * loud, at, rise: 0.002 },
];
/** A plate or a jar, set down. */
const dish = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch, length: 0.2 * long, loud: 0.26 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.42, length: 0.09 * long, loud: 0.1 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 4.1, length: 0.04 * long, loud: 0.04 * loud, at, rise: 0.001 },
];
/** The bell on the counter that says a dish is ready. */
const bell = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch, length: 1.1 * long, loud: 0.24 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2, length: 0.7 * long, loud: 0.1 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.98, length: 0.45 * long, loud: 0.06 * loud, at, rise: 0.001 },
];

/** Bubbles coming up through something thick, in no hurry. */
const simmer = (count: number, over: number, loud: number, at = 0, pitch = 190): Tone[] =>
  Array.from({ length: count }, (_, i): Tone => {
    const from = pitch * between(0.8, 1.6);
    return { wave: "sine", from, to: from * 1.8, length: between(0.06, 0.1), loud: 0.42 * loud * between(0.5, 1), at: at + (over * (i + Math.random())) / count, rise: 0.008 };
  });
/** Something dropped in. */
const plop = (pitch: number, loud: number, at = 0): Tone[] => [{ wave: "sine", from: pitch * 1.25, to: pitch * 0.8, length: 0.05, loud: 0.4 * loud, at, rise: 0.004 }, { wave: "sine", from: pitch * 0.8, to: pitch * 1.7, length: 0.13, loud: 0.5 * loud, at: at + 0.04, rise: 0.01 }];
/** Steam. It swells and fades, with nothing sharp about it. */
const steam = (loud: number, length: number, at = 0): Tone[] => [
  { wave: "noise", from: 1100, to: 2500, length, loud: 0.5 * loud, at, rise: length * 0.35, drive: 3, roil: 0.35 },
  { wave: "rumble", from: 420, to: 700, length: length * 0.9, loud: 0.3 * loud, at, rise: length * 0.3, drive: 5, roil: 0.4 },
];
/** A lid rattling on its pot. Closer together each time if it's settling. */
const lid = (count: number, loud: number, at = 0, apart = 0.06, settling = 1): Tone[] => {
  let when = at;
  return Array.from({ length: count }, (_, i) => {
    const one = dish(i % 2 ? 622.25 : 587.33, loud * (1 - (0.6 * i) / count), when, 0.45);
    when += apart * settling ** i;
    return one;
  }).flat();
};
/** A spoon going around in the pot. */
const stir = (loud: number, length: number, at = 0): Tone[] => [
  { wave: "noise", from: 380, to: 760, length, loud: 0.5 * loud, at, rise: length * 0.4, drive: 4, roil: 0.3 },
  { wave: "rumble", from: 300, to: 440, length, loud: 0.4 * loud, at, rise: length * 0.35, drive: 6, roil: 0.3 },
];
/** A pinch of something from a jar: grains, and not many. */
const pinch = (loud: number, at = 0): Tone[] => crunch(0.3 * loud, at, 0.09, 6).map((t) => ({ ...t, from: t.from * 1.5 }));

const made: TableSounds = {
  launch: ({ hard }) => [...board(note(0), 0.45 + 0.4 * hard), ...stir(0.5 + 0.7 * hard, 0.22 + 0.2 * hard, 0.02)],
  // The knife rocking on the board: as strong as a hit, since it's what the player does, but round.
  // The octave above is for a phone's speaker, which loses the rest.
  flip: ({ which }) => {
    const pitch = which ? 329.63 : 293.66;
    return [...board(pitch, 1.25), { wave: "sine", from: pitch * 2, length: 0.09, loud: 0.34, rise: 0.003 }];
  },
  nudge: () => [...board(146.83, 1.3, 0, 1.3), ...lid(3, 0.35, 0.05)],
  // Each hit since the ball was last on a flipper is a little higher.
  bumper: ({ which, hard, run }) => {
    const pitch = note([3, 1, 2, 0][which % 4] + Math.min(8, Math.floor(run / 2)) + 2);
    return [...pan(pitch, 0.8 + 0.5 * hard, 0, 0.7 + 0.5 * hard), { wave: "rumble", from: 500, to: 150, length: 0.07, loud: 0.3 + 0.25 * hard, rise: 0.003, drive: 5 }];
  },
  // The rind.
  sling: ({ hard }) => [...board(note(2), 0.6 + 0.4 * hard, 0, 0.8), ...plop(note(5), 0.45, 0.004)],
  knock: ({ hard }) => tap(note(6), 0.1 + 0.35 * hard),
  // Picked, and it snaps off its stem.
  light: ({ high }) => [...crunch(0.28 + 0.15 * high, 0, 0.03, 5), ...board(note(5), 0.75, 0.035, 0.8), ...(high === 1 ? [...dish(note(10), 1, 0.09, 1.3), ...dish(note(12), 1, 0.16, 1.5)] : [])],
  // A jar from the spice rack.
  drop: ({ which, hard }) => [...dish(note(9 - (which % 4)), 1.1 + 0.5 * hard), ...board(note(1), 0.3 + 0.3 * hard, 0, 0.6), ...pinch(0.8, 0.05)],
  // All of it goes in, and the pot boils.
  bank: () => [...[0, 2, 3, 5].flatMap((n, i) => [...dish(note(n + 5), 1.2, i * 0.075), ...pinch(0.9, 0.03 + i * 0.075)]), ...simmer(9, 0.8, 1, 0.35), ...steam(0.8, 0.9, 0.35)],
  roll: ({ which }) => tap(note(7 + (which % 4)), 0.8),
  set: () => [0, 2, 3, 5].flatMap((n, i) => [...tap(note(n + 7), 0.9, i * 0.07), ...dish(note(n + 7), 0.5, i * 0.07)]),
  spin: ({ which }) => tap(which ? 880 : 783.99, 0.32),
  lane: () => [...steam(0.5, 0.25), ...tap(note(8), 0.9, 0.06), ...tap(note(10), 0.9, 0.13)],
  // Into the pot, and out through the hatch on a plate.
  caught: ({ which }) => (which ? [...board(note(0), 0.7), ...dish(note(7), 1.3, 0.02, 1.4), ...dish(note(9), 1, 0.13, 1.4)] : [...plop(note(0), 1.5), ...simmer(8, 0.6, 1, 0.16)]),
  thrown: ({ which }) => (which ? [...board(note(1), 0.8), ...dish(note(9), 0.7, 0.01)] : [...lid(3, 0.8, 0, 0.045), ...steam(0.9, 0.35), ...simmer(3, 0.15, 0.9, 0, 260)]),
  climb: () => [...stir(1.1, 0.5), ...[0, 1, 2, 3, 4].flatMap((i) => tap(note(4 + i), 0.28 + 0.06 * i, 0.04 + i * 0.07))],
  // Higher for each ramp in a row.
  ramp: ({ high }) => [...pan(note(4 + high), 1.2), ...tap(note(9 + high), 0.8, 0.09), ...pan(note(6 + high), 0.9, 0.09, 1.2)],
  // Two chops.
  step: () => [...chop(note(5), 0.4, 0.14), ...chop(note(7), 0.8, 0.28), ...dish(note(12), 0.6, 0.33, 1.4)],
  // Chopped up, and then the bell. Each dish starts a little higher.
  job: ({ which }) => [
    ...[0, 0, 2, 3, 5].flatMap((n, i) => chop(note(n + 2 + (which % 5)), 0.3 + 0.15 * i, 0.28 + [0, 0.12, 0.24, 0.36, 0.52][i])),
    ...bell(note(12), 1.2, 0.86, 1.3),
    ...bell(note(12), 1.2, 1.06, 1.6),
  ],
  extra: () => [...bell(note(10), 1.3, 0.25, 1.3), ...bell(note(13), 1.2, 0.45, 1.7)],
  // The steam lifting it, lid and all.
  blown: () => [...lid(5, 0.9, 0, 0.055), ...steam(1.6, 0.75), ...simmer(6, 0.4, 0.9)],
  // Every burner lights.
  hot: () => [...steam(1.1, 1.1, 0.02), ...[0, 2, 3, 5, 7].flatMap((n, i) => [...chop(note(n + 3), 0.5, 0.08 + i * 0.09), ...pan(note(n + 5), 0.8, 0.125 + i * 0.09, 1.3)]), ...simmer(12, 1.2, 0.9, 0.5)],
  // Smaller pieces are higher.
  chop: ({ which, high, hard }) => chop(note((high === 0 ? 2 : high < 3 ? 4 : 6) + (which % 3)), 0.4 + 0.6 * hard),
  // Swept off the board into the pot.
  chopped: () => [...chop(note(7), 0.7), ...crunch(0.3, 0.14, 0.2, 12), ...[3, 5, 7].flatMap((n, i) => plop(note(n), 0.9, 0.24 + i * 0.07)), ...simmer(4, 0.3, 0.7, 0.45)],
  cleared: () => [...[0, 1, 2, 3, 4, 5].flatMap((n, i) => chop(note(n + 4), 0.4 + 0.1 * i, i * 0.07)), ...dish(note(10), 1.2, 0.52, 1.5), ...dish(note(12), 1.2, 0.6, 1.8), ...simmer(7, 0.6, 0.9, 0.6)],
  // There's no water deep enough.
  splash: () => [],
  burning: () => simmer(Math.ceil(between(0, 3)), 0.25, 0.6, 0, 330),
  // The burners go out, and the lids settle.
  cooled: () => [...steam(0.7, 0.9), ...lid(7, 0.7, 0.1, 0.13, 0.78)],
  returned: () => [...steam(0.8, 0.35), ...tap(note(5), 1, 0.1), ...tap(note(8), 1, 0.18)],
  // Dropped, and it bounces on the floor.
  lost: () => [5, 3, 0].flatMap((n, i) => [...board(note(n), 1.1 - 0.15 * i, i * 0.13, 1.3), ...pan(note(n), 0.5, i * 0.13)]),
  // A lid going around on the floor until it lies flat.
  over: () => [...[5, 3, 2, 0].flatMap((n, i) => [...board(note(n), 1.1, i * 0.17, 1.4), ...pan(note(n), 0.7, i * 0.17, 1.2 + 0.4 * i)]), ...lid(14, 0.8, 0.72, 0.17, 0.84)],
};

/** So several at once don't go past full volume, and it's as loud as the other tables. */
const LEVEL = 0.67;
export const kitchenSounds = Object.fromEntries(Object.entries(made).map(([name, parts]) => [name, (hit) => parts(hit).map((p) => ({ ...p, loud: p.loud * LEVEL }))])) as TableSounds;
