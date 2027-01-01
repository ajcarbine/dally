// The kitchen's sounds: a knife going through crisp greens to a wooden cutting board, wooden spoons on
// pans, a pot that simmers, and a kettle's whistle. They're the same in every theme. The spoons, and what
// rings, are on the forge's scale, so quick hits sound like a tune here too. The board never is: see BOARD.
import { between, type Tone } from "../sounds";
import type { TableSounds } from "./sounds";

const SCALE = [261.63, 293.66, 329.63, 392, 440];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/**
 * How a thick board rings when it's struck: the pitch, how loud, and for how long. No two line up, and none
 * is much louder than the next, so there's a "tock" but no note. One clear note that lasts, or a run of them
 * up a scale, is a xylophone.
 */
const BOARD: [number, number, number][] = [
  [196, 0.34, 0.1],
  [347, 0.4, 0.085],
  [563, 0.38, 0.065],
  [874, 0.3, 0.045],
  [1390, 0.2, 0.03],
  [2130, 0.12, 0.02],
];
/** Something meeting the cutting board. `high` is 1 for the middle of it, and more toward the edge, where it's higher. */
const board = (high: number, loud: number, at = 0, long = 1): Tone[] => [
  ...BOARD.map(([from, l, length]): Tone => ({ wave: "sine", from: from * high * between(0.98, 1.02), length: length * long, loud: l * loud, at, rise: 0.001 })),
  { wave: "rumble", from: 700 * high, to: 180, length: 0.055 * long, loud: 0.4 * loud, at, rise: 0.001, drive: 4 },
];
/** A wooden spoon tapping something. */
const tap = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch, length: 0.07, loud: 0.42 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.76, length: 0.028, loud: 0.13 * loud, at, rise: 0.001 },
];
/** The longest a snap lasts, so the last of them can be over before the knife lands. */
const SNAP = 0.018;
/**
 * Crisp greens giving way: a lot of little snaps, each at a pitch of its own. One burst of hiss would be
 * simpler, but over the knock of the board that's a snare drum.
 */
const crunch = (loud: number, at = 0, over = 0.04, count = 8): Tone[] =>
  Array.from({ length: count }, (_, i) => ({
    wave: "noise",
    from: between(1300, 3600),
    length: between(0.007, SNAP),
    loud: loud * between(0.35, 0.9),
    at: at + (over * (i + Math.random())) / count,
    rise: 0.001,
    drive: 3,
  }));
/**
 * The edge of the knife landing: a tick that's over before it can be heard as hiss, and a trace of steel.
 * It's what tells a knife from a knuckle.
 */
const edge = (loud: number, at = 0): Tone[] => [
  { wave: "noise", from: 2900, to: 1500, length: 0.012, loud: 1.1 * loud, at, rise: 0.0005 },
  { wave: "sine", from: 3370, length: 0.05, loud: 0.035 * loud, at, rise: 0.001 },
  { wave: "sine", from: 5230, length: 0.035, loud: 0.025 * loud, at, rise: 0.001 },
];
/**
 * A chop. `through` is how long the knife is in the greens before it meets the board. Much less than this and
 * the ear can't tell which came first, and the louder one seems to.
 */
const chop = (high: number, hard: number, at = 0, through = 0.06): Tone[] => {
  const loud = 0.75 + 0.45 * hard;
  return [...crunch(0.7 + 0.35 * hard, at, through - SNAP, Math.round(through * 120)), ...edge(loud, at + through), ...board(high, loud, at + through)];
};
/**
 * A cook's quick, even chopping. It stays in one place on the board, and only the last is firm. The gap after
 * each is longer than the cut before the next, so a crunch belongs to the knock that follows it.
 */
const chops = (count: number, hard: number, at = 0, apart = 0.115): Tone[] =>
  Array.from({ length: count }, (_, i) => chop(between(0.97, 1.03), i === count - 1 ? hard + 0.3 : hard * between(0.8, 1), at + i * apart, 0.042)).flat();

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
/** Steam. It swells and fades like a wave on the reef, so only the pot has it, and only briefly. */
const steam = (loud: number, length: number, at = 0): Tone[] => [
  { wave: "noise", from: 1100, to: 2500, length, loud: 0.5 * loud, at, rise: length * 0.35, drive: 3, roil: 0.35 },
  { wave: "rumble", from: 420, to: 700, length: length * 0.9, loud: 0.3 * loud, at, rise: length * 0.3, drive: 5, roil: 0.4 },
];
/**
 * A kettle coming to the boil: two whistles sliding up together, unsteady, with a thin jet of steam. There's
 * nothing low in it, and no slow swell of noise, because that's the reef's tide. `off` is the heat going off
 * under it, so it dies away downward.
 */
const whistle = (loud: number, length: number, at = 0, off = false): Tone[] => {
  const rise = off ? 0.02 : length * 0.6;
  return [
    ...[note(15), note(17)].map((high, i): Tone => ({ wave: "sine", from: off ? high : high * 0.65, to: off ? high * 0.5 : high, length, loud: (0.28 - 0.09 * i) * loud, at, rise, roil: 0.3 })),
    { wave: "hiss", from: off ? 5600 : 4200, to: off ? 4200 : 5600, length: length * 0.9, loud: 0.13 * loud, at, rise: off ? 0.02 : length * 0.4, roil: 0.3 },
  ];
};
/** A lid rattling on its pot. Closer together each time if it's settling. */
const lid = (count: number, loud: number, at = 0, apart = 0.06, settling = 1): Tone[] => {
  let when = at;
  return Array.from({ length: count }, (_, i) => {
    const one = dish(i % 2 ? 622.25 : 587.33, loud * (1 - (0.6 * i) / count), when, 0.45);
    when += apart * settling ** i;
    return one;
  }).flat();
};
/** One click of something small: a stove's lighter, or the teeth of a pepper mill. */
const tick = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "noise", from: pitch, length: 0.01, loud: 0.8 * loud, at, rise: 0.0005 },
  { wave: "sine", from: pitch * 0.62, length: 0.022, loud: 0.16 * loud, at, rise: 0.001 },
];
/** A turn of a pepper mill, quicker as it goes. Each click is apart from the next, so it never runs into a hiss. */
const mill = (count: number, loud: number, at = 0): Tone[] => {
  let when = at;
  return Array.from({ length: count }, (_, i) => {
    const one = tick((i % 2 ? 1500 : 1750) * between(0.95, 1.05), loud * (0.6 + (0.4 * i) / count), when);
    when += 0.052 * 0.94 ** i;
    return one;
  }).flat();
};
/** A pinch of something from a jar: grains, and not many. */
const pinch = (loud: number, at = 0): Tone[] => crunch(0.3 * loud, at, 0.09, 6).map((t) => ({ ...t, from: t.from * 1.5 }));

const made: TableSounds = {
  // A pepper mill, and more of a turn for a harder launch.
  launch: ({ hard }) => [...board(0.9, 0.55 + 0.45 * hard), ...mill(4 + Math.round(6 * hard), 0.7 + 0.4 * hard, 0.04)],
  // The heel of the knife rocking down onto the board: as strong as a hit, since it's what the player does.
  // There are no greens under it, and less of a tick, since this is what's heard most.
  flip: ({ which }) => [...edge(0.4), ...board(which ? 1.08 : 0.96, 1.25, 0, 1.1)],
  nudge: () => [...board(0.7, 1.3, 0, 1.3), ...lid(3, 0.35, 0.05)],
  // Each hit since the ball was last on a flipper is a little higher.
  bumper: ({ which, hard, run }) => {
    const pitch = note([3, 1, 2, 0][which % 4] + Math.min(8, Math.floor(run / 2)) + 2);
    return [...pan(pitch, 0.8 + 0.5 * hard, 0, 0.7 + 0.5 * hard), { wave: "rumble", from: 500, to: 150, length: 0.07, loud: 0.3 + 0.25 * hard, rise: 0.003, drive: 5 }];
  },
  // The rind.
  sling: ({ hard }) => [...board(1.15, 0.6 + 0.4 * hard, 0, 0.8), ...plop(note(5), 0.45, 0.004)],
  knock: ({ hard }) => tap(note(6), 0.1 + 0.35 * hard),
  // Picked, and it snaps off its stem.
  light: ({ high }) => [...crunch(0.4 + 0.15 * high, 0, 0.037, 5), ...board(1.3, 0.75, 0.055, 0.8), ...(high === 1 ? [...dish(note(10), 1, 0.11, 1.3), ...dish(note(12), 1, 0.18, 1.5)] : [])],
  // A jar from the spice rack.
  drop: ({ which, hard }) => [...dish(note(9 - (which % 4)), 1.1 + 0.5 * hard), ...board(1.1, 0.3 + 0.3 * hard, 0, 0.6), ...pinch(0.8, 0.05)],
  // All of it goes in, and the pot boils until its lid rattles.
  bank: () => [...[0, 2, 3, 5].flatMap((n, i) => [...dish(note(n + 5), 1.7, i * 0.075, 1.2), ...board(1.1, 0.5, i * 0.075, 0.6), ...pinch(0.9, 0.03 + i * 0.075)]), ...simmer(4, 0.5, 0.9, 0.34), ...lid(9, 1.5, 0.38, 0.07, 0.95)],
  roll: ({ which }) => tap(note(7 + (which % 4)), 0.8),
  set: () => [0, 2, 3, 5].flatMap((n, i) => [...tap(note(n + 7), 0.9, i * 0.07), ...dish(note(n + 7), 0.5, i * 0.07)]),
  spin: ({ which }) => tap(which ? 880 : 783.99, 0.32),
  // Two taps, and a pinch of salt.
  lane: () => [...tap(note(8), 1.2, 0), ...tap(note(10), 1.2, 0.075), ...pinch(1, 0.11)],
  // Into the pot, and out through the hatch on a plate.
  caught: ({ which }) => (which ? [...board(0.9, 0.7), ...dish(note(7), 1.3, 0.02, 1.4), ...dish(note(9), 1, 0.13, 1.4)] : [...plop(note(0), 1.5), ...simmer(8, 0.6, 1, 0.16)]),
  thrown: ({ which }) => (which ? [...board(1, 0.8), ...dish(note(9), 0.7, 0.01)] : [...lid(3, 0.8, 0, 0.045), ...steam(0.9, 0.35), ...simmer(3, 0.15, 0.9, 0, 260)]),
  // The spoon going around the pot, knocking on its side, quicker as it goes.
  climb: () => [0, 2, 1, 3, 2, 4, 5].flatMap((n, i) => pan(note(n + 3), 0.5 + 0.06 * i, 0.085 * i - 0.004 * i * i, 0.45)),
  // Higher for each ramp in a row.
  ramp: ({ high }) => [...pan(note(4 + high), 1.2), ...tap(note(9 + high), 0.8, 0.09), ...pan(note(6 + high), 0.9, 0.09, 1.2)],
  // Two chops.
  step: () => [...chops(2, 0.5, 0.14, 0.13), ...dish(note(12), 0.6, 0.35, 1.4)],
  // Chopped up, and then the bell.
  job: () => [
    ...chops(5, 0.6, 0.25),
    ...bell(note(12), 1.2, 0.86, 1.3),
    ...bell(note(12), 1.2, 1.06, 1.6),
  ],
  extra: () => [...bell(note(10), 1.3, 0.25, 1.3), ...bell(note(13), 1.2, 0.45, 1.7)],
  // The steam lifting it, lid and all, with a whistle.
  blown: () => [...lid(5, 0.9, 0, 0.055), ...whistle(1, 0.85, 0.03), ...simmer(6, 0.4, 0.9)],
  // The lighter clicks, every burner catches, and the kettle boils.
  hot: () => [
    ...[0, 0.05, 0.1].flatMap((at) => tick(2600, 1, at)),
    ...chops(5, 0.5, 0.123, 0.09),
    ...[0, 2, 3, 5, 7].flatMap((n, i) => pan(note(n + 5), 0.8, 0.165 + i * 0.09, 1.3)),
    ...whistle(0.9, 0.9, 0.4),
  ],
  // Smaller pieces are a little higher, and so is each vegetable along the board.
  chop: ({ which, high, hard }) => chop((high === 0 ? 0.92 : high < 3 ? 1 : 1.08) + 0.03 * (which % 3), 0.4 + 0.6 * hard),
  // These two come with the chop that did it, so each goes on from where the last leaves off. The rest of it is
  // chopped up quickly, and dropped in the pot. Nothing crunches after the last knock.
  chopped: () => [...chops(3, 0.5, 0.133), ...[3, 5, 7].flatMap((n, i) => plop(note(n), 0.9, 0.47 + i * 0.07)), ...simmer(4, 0.3, 0.7, 0.68)],
  cleared: () => [...chops(5, 0.6, 0.478), ...dish(note(10), 1.2, 1.07, 1.5), ...dish(note(12), 1.2, 1.15, 1.8), ...simmer(7, 0.6, 0.9, 1.15)],
  // There's no water deep enough.
  splash: () => [],
  burning: () => simmer(Math.ceil(between(0, 3)), 0.25, 0.6, 0, 330),
  // The burners click off, the kettle dies away, and the lids settle.
  cooled: () => [...tick(2200, 1), ...tick(1900, 1, 0.09), ...whistle(0.8, 0.9, 0.05, true), ...lid(7, 0.8, 0.2, 0.13, 0.78)],
  // Toast popping up, and the plate it lands on.
  returned: () => [...edge(0.7), ...board(1.35, 0.9, 0, 0.7), ...lid(3, 0.6, 0.02, 0.035), ...dish(note(8), 1.1, 0.14), ...dish(note(10), 1.1, 0.22, 1.4)],
  // Dropped, and it bounces on the floor.
  lost: () => [5, 3, 0].flatMap((n, i) => [...board(1 - 0.1 * i, 1.1 - 0.15 * i, i * 0.13, 1.3), ...pan(note(n), 0.5, i * 0.13)]),
  // A lid going around on the floor until it lies flat.
  over: () => [...[5, 3, 2, 0].flatMap((n, i) => [...board(1.1 - 0.1 * i, 1.1, i * 0.17, 1.4), ...pan(note(n), 0.7, i * 0.17, 1.2 + 0.4 * i)]), ...lid(14, 0.8, 0.72, 0.17, 0.84)],
};

/** So several at once don't go past full volume, and it's as loud as the other tables. */
const LEVEL = 0.67;
export const kitchenSounds = Object.fromEntries(Object.entries(made).map(([name, parts]) => [name, (hit) => parts(hit).map((p) => ({ ...p, loud: p.loud * LEVEL }))])) as TableSounds;
