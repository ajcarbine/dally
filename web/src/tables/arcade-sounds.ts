// The arcade's sounds: a machine from before they had speakers. A box of three chimes, a bell, a clicker for the
// reels, coils that thump as they pull, and the knocker, a rod that hits the inside of the cabinet. They're the
// same in every theme. The chimes are on the forge's scale, so quick hits sound like a tune here too.
//
// In the little machine, everything is the same but smaller: higher, shorter, and not as loud.
import { between, type Part, type Tone } from "../sounds";
import type { Hit, TableSounds } from "./sounds";

const SCALE = [523.25, 587.33, 659.25, 783.99, 880];
/** A note of the scale, from 0, going on up through the next octaves. */
const note = (i: number) => SCALE[i % SCALE.length] * 2 ** Math.floor(i / SCALE.length);

/** A coil pulling its plunger in: a thump, and the click of it reaching the end. */
const coil = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch * 1.55, to: pitch * 0.8, length: 0.085, loud: 0.5 * loud, at, rise: 0.002, drive: 5 },
  { wave: "triangle", from: pitch * 4.3, to: pitch * 3.4, length: 0.022, loud: 0.26 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 9.1, length: 0.012, loud: 0.1 * loud, at: at + 0.006, rise: 0.0008 },
];
/** A chime: a steel bar over a tube, struck by a plunger. The tube is what makes it mellow, and keeps it going. */
const chime = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch, length: 0.95 * long, loud: 0.3 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 1.003, length: 0.7 * long, loud: 0.1 * loud, at, rise: 0.002 },
  { wave: "sine", from: pitch * 2.756, length: 0.26 * long, loud: 0.09 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 5.404, length: 0.07 * long, loud: 0.05 * loud, at, rise: 0.001 },
  { wave: "triangle", from: 310, to: 220, length: 0.02, loud: 0.13 * loud, at, rise: 0.001 },
];
const chimes = (notes: number[], apart: number, loud: number, at = 0, long = 1) => notes.flatMap((n, i) => chime(note(n), loud, at + i * apart, long));
/** A bell with a clapper that keeps going, as on a telephone. */
const bell = (pitch: number, loud: number, length: number, at = 0): Tone[] =>
  Array.from({ length: Math.max(1, Math.round(length * 19)) }, (_, i): Tone[] => [
    { wave: "sine", from: pitch * (i % 2 ? 1.19 : 1), length: 0.2, loud: 0.15 * loud, at: at + i / 19, rise: 0.001 },
    { wave: "sine", from: pitch * 2.71 * (i % 2 ? 1.19 : 1), length: 0.09, loud: 0.07 * loud, at: at + i / 19, rise: 0.001 },
  ]).flat();
/** A switch or a relay, or a reel going on to its next digit. */
const click = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "triangle", from: pitch * 1.2, to: pitch * 0.8, length: 0.014, loud: 0.3 * loud, at, rise: 0.0008 },
  { wave: "sine", from: pitch * 2.6, length: 0.008, loud: 0.13 * loud, at, rise: 0.0005 },
];
/** The reels catching up with the points. The gaps aren't quite even. */
const reels = (count: number, loud: number, at = 0) => Array.from({ length: count }, (_, i) => click(between(880, 1010), loud, at + i * 0.062 + between(0, 0.008))).flat();
/** The knocker. There's nothing subtle about it: it's for a free game. */
const knocker = (loud: number, at = 0): Tone[] => [
  { wave: "sine", from: 265, to: 92, length: 0.14, loud: 0.62 * loud, at, rise: 0.001, drive: 9 },
  { wave: "triangle", from: 720, to: 430, length: 0.035, loud: 0.42 * loud, at, rise: 0.0008, drive: 4 },
  { wave: "sine", from: 1610, length: 0.018, loud: 0.17 * loud, at, rise: 0.0006 },
  { wave: "sine", from: 148, to: 120, length: 0.2, loud: 0.2 * loud, at: at + 0.012, rise: 0.004, drive: 4 },
];
/** A steel ball on steel. */
const steel = (pitch: number, loud: number, at = 0, long = 1): Tone[] => [
  { wave: "sine", from: pitch, length: 0.1 * long, loud: 0.16 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 2.32, length: 0.06 * long, loud: 0.09 * loud, at, rise: 0.001 },
  { wave: "sine", from: pitch * 4.1, length: 0.03 * long, loud: 0.05 * loud, at, rise: 0.0008 },
];
/** A rubber ring. */
const rubber = (pitch: number, loud: number, at = 0): Tone[] => [{ wave: "triangle", from: pitch * 1.3, to: pitch * 0.85, length: 0.06, loud: 0.34 * loud, at, rise: 0.002, drive: 3 }];
/** A card going over on its back. It's wood, whatever's painted on it. */
const card = (pitch: number, loud: number, at = 0): Tone[] => [
  { wave: "sine", from: pitch * 1.1, to: pitch * 0.92, length: 0.06, loud: 0.42 * loud, at, rise: 0.001, drive: 3 },
  { wave: "sine", from: pitch * 3.9, length: 0.025, loud: 0.16 * loud, at, rise: 0.0008 },
];
/** Up or down through the glass and into the other machine: every chime in the box, and the floor going by. */
const through = (notes: number[], up: boolean): Tone[] => [
  ...notes.flatMap((n, i) => chime(note(n), 0.5 + 0.06 * i, i * 0.058, 0.55)),
  { wave: "sine", from: up ? 130 : 460, to: up ? 460 : 130, length: 0.52, loud: 0.3, rise: 0.16, drive: 3 },
  { wave: "triangle", from: up ? 262 : 925, to: up ? 925 : 262, length: 0.5, loud: 0.09, rise: 0.2 },
];

const made: TableSounds = {
  // The spring, and then the ball rolling up the lane.
  launch: ({ hard }) => [
    ...coil(120 + 30 * hard, 0.55 + 0.45 * hard),
    ...[0, 0.07, 0.15].flatMap((at, i): Tone[] => [{ wave: "triangle", from: 300 - 40 * i, to: 210 - 30 * i, length: 0.07, loud: (0.3 - 0.08 * i) * (0.5 + hard), at: 0.015 + at, rise: 0.003 }]),
    ...steel(1480, 0.5 * hard, 0.03),
  ],
  // A flipper's coil is the biggest there is, but it's heard the most, so it's round.
  flip: ({ which }) => coil(which ? 128 : 116, 0.85),
  nudge: () => [...coil(78, 1.15), ...steel(1900, 0.45, 0.05), ...steel(2240, 0.35, 0.1)],
  // The coil, and a chime. Each hit since the ball was last on a flipper is a little higher.
  bumper: ({ which, hard, run }) => [...coil(150 + 9 * (which % 5), 0.6 + 0.35 * hard), ...chime(note([2, 0, 3, 1, 4][which % 5] + Math.min(6, Math.floor(run / 2))), 0.62 + 0.3 * hard, 0.01, 0.6)],
  sling: ({ hard }) => [...rubber(300, 0.5 + 0.3 * hard), ...coil(176, 0.45 + 0.35 * hard), ...click(940, 0.4, 0.03)],
  knock: ({ hard }) => [...rubber(240, 0.2 + 0.4 * hard), ...steel(1650, 0.1 + 0.3 * hard, 0, 0.6)],
  // A relay, and the lamp's chime, which is surer once it's all the way lit.
  light: ({ high }) => [...click(700, 1), ...chime(note(2 + Math.round(3 * high)), 0.4 + 0.3 * high, 0.015, 0.5), ...(high === 1 ? [...click(820, 0.9, 0.09), ...chimes([7, 9], 0.08, 0.7, 0.1, 0.9)] : [])],
  drop: ({ which, hard }) => [...card(330 - 22 * (which % 3), 0.85 + 0.4 * hard), ...click(1100, 0.5, 0.02)],
  // All of them down, and the coil that stands them back up.
  bank: () => [...[0, 1, 2].flatMap((i) => card(300 + 60 * i, 0.6, 0.04 * i)), ...coil(104, 0.95, 0.16), ...chimes([3, 5, 7], 0.085, 0.75, 0.2)],
  roll: ({ which }) => [...click(1240, 0.6), ...chime(note(5 + (which % 4)), 0.42, 0.01, 0.4)],
  set: () => [...chimes([5, 7, 8, 10], 0.07, 0.72), ...reels(4, 0.5, 0.05)],
  spin: ({ which }) => click(which ? 1180 : 1040, 0.85),
  lane: () => [...click(1320, 0.7), ...chimes([4, 6], 0.055, 0.5, 0.01, 0.5)],
  // Into the saucer, where it rattles around, or up against the back of the scoop.
  caught: ({ which }) =>
    which
      ? [...coil(92, 0.9), ...steel(980, 1.5), ...steel(1210, 0.9, 0.07)]
      : [0, 0.085, 0.155, 0.21, 0.25, 0.28].flatMap((at, i) => [...steel(1180 + 70 * i, 1.7 - 0.2 * i, at, 0.9), ...rubber(210, 0.75 - 0.1 * i, at)]),
  thrown: ({ which }) => [...coil(which ? 96 : 110, 1.15), ...steel(1420, 0.55, 0.015)],
  // Steel on wire, faster as it goes.
  climb: () => Array.from({ length: 11 }, (_, i) => steel(900 + 75 * i, 0.38 + 0.03 * i, 0.56 * (i / 11) ** 0.85, 0.7)).flat(),
  // Higher for each ramp in a row.
  ramp: ({ high }) => [...chimes([2 + high, 4 + high, 6 + high], 0.075, 0.8), ...reels(3, 0.45, 0.06)],
  step: () => [...chimes([5, 5, 7], 0.1, 0.85), ...reels(3, 0.5, 0.05)],
  // What everyone in the arcade turns around for.
  job: () => [...knocker(0.95), ...chimes([3, 5, 7, 8, 10], 0.095, 0.85, 0.16), ...bell(1318.51, 0.75, 0.42, 0.66), ...reels(9, 0.5, 0.16)],
  extra: () => [...knocker(1), ...knocker(0.85, 0.24), ...chimes([5, 7, 10], 0.1, 0.9, 0.44)],
  // The spring at the bottom of a lane on the outside.
  blown: () => [
    ...coil(100, 1.1),
    ...Array.from({ length: 6 }, (_, i): Tone => ({ wave: "triangle", from: 240 + 48 * i, to: 300 + 48 * i, length: 0.06, loud: 0.3 * 0.84 ** i, at: 0.03 + 0.045 * i, rise: 0.008, drive: 3 })),
  ],
  hot: () => [...bell(1174.66, 0.95, 0.5), ...chimes([5, 7, 8, 10, 12], 0.09, 0.8, 0.12), ...chime(note(10), 0.9, 0.62, 1.3), ...coil(96, 0.8, 0.62)],
  // A motor turning over, somewhere in the cabinet.
  burning: () => (Math.random() < 0.35 ? click(between(420, 560), 0.22) : []),
  // The lamps go out, one relay after another.
  cooled: () => [0, 0.09, 0.2].flatMap((at, i) => [...click(760 - 140 * i, 0.95, at), ...chime(note(4 - 2 * i), 0.5, at, 0.5)]),
  returned: () => [...coil(104, 1), ...chimes([2, 5], 0.09, 0.75, 0.06)],
  // Down the trough, and into the box with the rest.
  lost: () => [...[0, 0.13, 0.25, 0.36].flatMap((at, i): Tone[] => [{ wave: "triangle", from: 230 - 28 * i, to: 170 - 24 * i, length: 0.12, loud: 0.34, at, rise: 0.01, drive: 3 }]), ...steel(760, 0.9, 0.47), ...coil(72, 0.8, 0.47)],
  // The match, and then it's switched off.
  over: () => [...chimes([7, 5, 3], 0.2, 0.85, 0, 1.1), ...chime(note(0) / 2, 1, 0.64, 1.6), ...coil(70, 0.95, 0.64), ...click(520, 0.8, 1)],
  dive: () => through([0, 2, 3, 5, 7, 8, 10, 12], true),
  surface: () => through([10, 8, 7, 5, 3, 2], false),
  // All the way down, and out at the top. It's the most there is to win, so it gets everything.
  loop: () => [...through([0, 2, 3, 5, 7, 8, 10, 12, 13, 15], true), ...[0.6, 0.82, 1.04].flatMap((at) => knocker(0.9, at)), ...bell(1318.51, 0.85, 0.75, 0.62), ...chimes([10, 12, 13, 15], 0.11, 0.85, 1.1, 1.3), ...reels(14, 0.45, 0.6)],
};

/** So several at once don't go past full volume, and it's as loud as the other tables. */
const LEVEL = 0.85;
/** How much higher, shorter, and quieter the little machine is. */
const SMALL = { pitch: 1.5, length: 0.75, loud: 0.72 };
function voiced(make: (hit: Hit) => Part[]) {
  return (hit: Hit) =>
    make(hit).map((p) => {
      if ("recording" in p) return p;
      const { pitch, length, loud } = hit.small ? SMALL : { pitch: 1, length: 1, loud: 1 };
      return { ...p, from: p.from * pitch, to: p.to && p.to * pitch, length: p.length * length, loud: p.loud * loud * LEVEL };
    });
}
export const arcadeSounds = Object.fromEntries(Object.entries(made).map(([name, make]) => [name, voiced(make)])) as TableSounds;
