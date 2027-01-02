import "./pinball.css";
import { appearanceButton } from "../appearance";
import { fromB64, toB64 } from "../bytes";
import { icons } from "../icons";
import { drawing, TABLES, themeTable, type TableLook } from "../tables";
import { playHit, type Hit, type TableSound } from "../tables/sounds";
import { bindOptions, loadOptions, optionsHtml, store } from "../ui";
import { Pinball, randomSeed } from "../wasm";

// No record of past games: only the one in play on each table is saved, with its points.

/** The game that's open, whichever table it's on. The rest are under this and their table's number. */
const SAVE_KEY = "dally.pinball.v1";
const OPTIONS_KEY = "dally.pinball.options";

// As in the Rust core. Lengths are in tenths of the table's width.
const WIDTH = 10;
const HEIGHT = 18;
const FLIPPER_LENGTH = 1.6;
const FLIPPER_ENDS = [0.28, 0.16];
/** How far a flipper's end is below level at rest, in degrees. */
const FLIPPER_REST = 28;

/** How far a finger pulls the plunger all the way back. */
const PULL_LENGTH = 3.2;
/** How far it goes before that's what it's doing, in pixels. Until then, it could be a tap on a flipper. */
const PULL_STARTS = 10;
/** How far the plunger itself goes. */
const PLUNGER_TRAVEL = 1.3;
/** Seconds for a key to pull it all the way. */
const KEY_PULL = 0.9;
/** The least pull that counts as one. */
const LEAST_PULL = 0.03;

/** Of the usual speed, with the option on. */
const SLOW = 0.7;
/** The most seconds a frame can count for, so a hitch slows the ball rather than losing it. */
const LONGEST_FRAME = 0.05;
/** Milliseconds for the ball to get back up to speed after a pause, so there's time to reach it. */
const EASE = 1000;
/** Milliseconds between saves while the ball is in motion. */
const SAVE_EVERY = 2000;
/** The slowest that running into a wall makes a sound. */
const LOUD_KNOCK = 9;
/** The speed of a hit that's as loud as they get. */
const HARDEST = 24;
/** For the first ramp, as in the Rust core. */
const RAMP_POINTS = 1000;
/** How often a spark is heard while everything scores more, on average, in seconds. */
const SPARKS = 0.6;
/** As a game starts. */
const BALLS = 3;
/** The least points that are shown where they're made. */
const SHOWN_POINTS = 1000;
/** How far apart they are, across and down. */
const GAIN_SIZE = [2, 1.4];
/** A finger that goes this far this soon nudges the table. In pixels and milliseconds. */
const FLICK = { far: 36, soon: 130 };

/** What can happen, in the Rust core's order. */
enum What { Bumper, Sling, Knock, Light, Drop, Bank, Spin, Lane, Blown, Hot, Cooled, Returned, Lost, Roll, Set, Caught, Thrown, Climb, Ramp, Step, Job, Extra, Splash, Chop, Chopped, Cleared, Crack, Open, Crystal, Emerge, Gone, Clack, Ride, Around, Flung, Dive, Surface, Loop }
/** How many numbers there are for each. */
const EVENT = 7;
/** What a job's step can ask for. Any past these are holes, in order. */
const GOAL_BUMPER = 0;
const GOAL_RAMP = 1;
const GOAL_BANK = 2;
const GOAL_CHOP = 3;
const GOAL_GEODE = 4;
const GOAL_PINWHEEL = 5;
const GOAL_DIVE = 6;
const GOAL_HOLE = 7;
/** What points can be multiplied by. */
const MULTIPLIERS = [2, 3, 4, 5];
/** How far a ramp's rails are from its middle. */
const RAIL = 0.31;
/** How many of a ramp's points have a floor under them. */
const RAMP_FLOOR = 34;
/** And how many before it's all the way up. */
const RAMP_RISE = 44;
/** Half the width of a tunnel's openings. */
const SLOT = 0.29;
const PORTHOLE = 0.35;
/** What has hold of a ball, if it isn't a ramp: nothing, a hole, a pinwheel, or the little machine. */
const FREE = -1;
const SUNK = -2;
const RIDING = -3;
const INSIDE = -4;
/** Seconds for the view to go into the little machine, or back out. */
const ZOOM = 0.55;
/** What's drawn on the smallest table of all. */
const TINY = ".pb-art, .pb-solids, .pb-table, .pb-bumper, .pb-ramps";
/** How many steps of the way there are worked out. It's straight from one to the next. */
const ZOOM_FRAMES = 30;
/** How fast the ball goes as it starts, next to its usual speed, so it can be followed. */
const ZOOM_SLOWS = 0.15;
/** Half the width of the way into it, as in the Rust core. */
const DOOR = 0.55;
/** How many vanes a pinwheel has, as in the Rust core. */
const VANES = 6;
/** The fastest that one turns, in degrees a second. */
const FASTEST_WHIRL = 800;
/** How far ahead of a ball on a pinwheel the mark for where it would fly off to is. */
const AIM = 0.8;
/** How near the middle of a ball is to a gate on its way in, and past it on its way out, while the gate is held open. */
const GATE_NEAR = 0.4;
const GATE_PAST = 0.75;
/** One that's stopped by a gate doesn't get this close. */
const GATE_STOPS = 0.27;
/** Each gate has its hinge at the end that's nearer to this, so it swings clear of the ball. */
const GATE_MIDDLE = [4.6, 6];
/** The way shadows fall. The light is to the upper left of every table, and the drawings in tables/ match. */
const FALLS = [0.6, 1];
/** How far the shadows of things go: the higher, the farther. */
const WALL_HEIGHT = 0.24;
const FLIPPER_HEIGHT = 0.24;
/** A ramp's, once it's all the way up. */
const RAMP_HEIGHT = 0.4;
/** What's fixed to a wall, a lantern, and a gate. */
const PART_HEIGHT = 0.17;
const LIGHT_HEIGHT = 0.12;
const GATE_HEIGHT = 0.1;
/** What's on the cutting board. */
const VEG_HEIGHT = 0.11;
const GEODE_HEIGHT = 0.2;
/** How many times a geode visibly cracks before it opens. */
const CRACKS = 4;
/** What each vegetable can be in: all of it, two halves, and then slices. */
const PIECES = ["whole", "left", "right", "slice", "slice", "slice", "slice"];
/** There's no water past this, in the lane that a ball is launched up. */
const SHORE = 9.2;
/** How deep a tunnel's openings are. */
const PIT_DEPTH = 0.2;

/** The least reels there are for points, where there are any. */
const REELS = 6;
/** Every digit, twice, so a reel can go on past 9. */
const REEL = "01234567890123456789".split("").join("<br>");
const REEL_DIGITS = 20;
/** Milliseconds for a reel to turn, and more for each digit it goes past. */
const REEL_MS = 110;
const REEL_STEP_MS = 22;

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const OPTIONS = {
  slow: { label: "Slower ball", on: reducedMotion() },
};

const KEYS = [
  ["← / →", "Flippers"],
  ["↓ or Space", "Hold to pull the plunger, let go to launch"],
  ["↑, A, or D", "Nudge up, left, or right"],
  ["Esc or P", "Pause or resume"],
];

/** A flipper that turns around 0, 0 and points right. */
export const flipperPath = (() => {
  const [big, small] = FLIPPER_ENDS;
  const lean = (big - small) / FLIPPER_LENGTH;
  const level = Math.sqrt(1 - lean * lean);
  const at = (x: number, r: number, side: number) => `${(x + r * lean).toFixed(3)} ${(side * r * level).toFixed(3)}`;
  return `M${at(0, big, -1)}L${at(FLIPPER_LENGTH, small, -1)}A${small} ${small} 0 0 1 ${at(FLIPPER_LENGTH, small, 1)}L${at(0, big, 1)}A${big} ${big} 0 1 1 ${at(0, big, -1)}z`;
})();

/** Numbers in groups of `size`. */
const groups = (numbers: Float64Array, size: number) => Array.from({ length: numbers.length / size }, (_, i) => [...numbers.subarray(i * size, (i + 1) * size)]);

/** A length, as CSS. */
const u = (n: number) => `${n * 10}cqw`;

const arc = ([x, y, r, from, to]: number[]) => {
  const end = (degrees: number) => `${x + r * Math.cos((degrees * Math.PI) / 180)} ${y + r * Math.sin((degrees * Math.PI) / 180)}`;
  return `M${end(from)}A${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${end(to)}`;
};
const line = ([ax, ay, bx, by]: number[]) => `M${ax} ${ay}L${bx} ${by}`;
/** Where the shadow of something this high goes. */
const cast = (height: number) => FALLS.map((n) => (n * height).toFixed(3)).join(" ");
/** The CSS for something laid along a line: `x`, `y`, how long, and how far it's turned. */
const along = (ends: number[]) => {
  // Always from left to right, so nothing is upside down.
  const [ax, ay, bx, by] = ends[0] > ends[2] ? [ends[2], ends[3], ends[0], ends[1]] : ends;
  return `left:${u(ax)};top:${u(ay)};width:${u(Math.hypot(bx - ax, by - ay))};transform:rotate(${Math.atan2(by - ay, bx - ax)}rad)`;
};
const box = (x: number, y: number, r: number) => `left:${u(x - r)};top:${u(y - r)};width:${u(2 * r)}`;

/** Everywhere the shadow of a line falls, from its foot to its top. */
const lineCast = ([ax, ay, bx, by]: number[], height: number) => {
  const [x, y] = FALLS.map((n) => n * height);
  return `<path d="M${ax} ${ay}L${bx} ${by}l${x} ${y}L${ax + x} ${ay + y}z"/>`;
};
const arcCast = ([x, y, r, from, to]: number[], height: number) => {
  const [dx, dy] = FALLS.map((n) => n * height);
  const end = (degrees: number, by: number) => `${x + dx * by + r * Math.cos((degrees * Math.PI) / 180)} ${y + dy * by + r * Math.sin((degrees * Math.PI) / 180)}`;
  const large = to - from > 180 ? 1 : 0;
  return `<path d="M${end(from, 0)}A${r} ${r} 0 ${large} 1 ${end(to, 0)}L${end(to, 1)}A${r} ${r} 0 ${large} 0 ${end(from, 1)}z"/>`;
};

/** A piece of a vegetable, which hides until what it's part of is chopped. */
function vegHtml([x, y, half, r, turn]: number[], i: number, art: ReturnType<typeof drawing>["art"]) {
  const [which, piece] = [Math.floor(i / PIECES.length), PIECES[i % PIECES.length]];
  const size = [half, r].map((n) => n * 100);
  return `<div class="pb-veg ${piece}" style="left:${u(x - half)};top:${u(y - r)};width:${u(2 * half)};height:${u(2 * r)};rotate:${turn}deg"><div>${art(`veg-${which}-${piece}`, "<i></i>", `${-size[0]} ${-size[1]} ${2 * size[0]} ${2 * size[1]}`)}</div></div>`;
}

/** The geode: what's inside it, the two halves of its shell, and the cracks across them. */
const geodeHtml = ([x, y, r]: number[], art: ReturnType<typeof drawing>["art"]) =>
  `<div class="pb-geode" style="${box(x, y, r)}"><div>${art("geode-open", `<i></i>`)}
    <div class="shell">${art("geode-left", `<i></i>`)}${art("geode-right", "")}${Array.from({ length: CRACKS - 1 }, (_, i) => `<div class="crack">${art(`geode-crack-${i}`, "<b></b>")}</div>`).join("")}</div></div></div>`;

/** A pinwheel: what it stands on, and the part that turns. */
function pinwheelHtml([x, y, r, way]: number[], i: number, art: ReturnType<typeof drawing>["art"]) {
  const vanes = Array.from({ length: VANES }, (_, n) => `<path transform="rotate(${(360 / VANES) * n})" d="M0 0L46 0Q30 ${-26 * way} 0 0z"/>`).join("");
  return `<div class="pb-pinwheel" style="${box(x, y, r)}"><div>${art(`stand-${i}`, `<i></i>`)}<div class="whirl">${art(`pinwheel-${i}`, `<svg viewBox="-50 -50 100 100" aria-hidden="true">${vanes}</svg>`)}</div></div></div>`;
}

/** A gate: a door that stands a little open, the way a ball goes through. */
function gateHtml([ax, ay, bx, by]: number[]) {
  const from = ([x, y]: number[]) => Math.hypot(x - GATE_MIDDLE[0], y - GATE_MIDDLE[1]);
  const second = from([bx, by]) < from([ax, ay]);
  const [x, y] = second ? [bx, by] : [ax, ay];
  // It opens upward from a line that points right, so it's turned over if its hinge is at the other end.
  const door = `width:${u(Math.hypot(bx - ax, by - ay) - 0.1)};transform:rotate(${Math.atan2(by - ay, bx - ax)}rad)${second ? " scaleX(-1)" : ""}`;
  const falls = FALLS.map((n) => u(n * GATE_HEIGHT));
  return `<div class="pb-gate" style="left:${u(x)};top:${u(y)}"><div class="shade" style="left:${falls[0]};top:${falls[1]};${door}"><i></i></div><div style="${door}"><i></i></div></div>`;
}

/** Two marks pointing up, for where a ball is worth sending, or will be sent. */
const chevrons = `<svg viewBox="0 0 12 14" aria-hidden="true"><path d="M2 6.5L6 2.5l4 4M2 12L6 8l4 4"/></svg>`;

/** A point `by` to the side of one on a path. */
function beside(points: number[][], i: number, by: number) {
  const [a, b] = [points[Math.max(0, i - 1)], points[Math.min(points.length - 1, i + 1)]];
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const length = Math.hypot(dx, dy);
  return `${(points[i][0] - (dy / length) * by).toFixed(3)} ${(points[i][1] + (dx / length) * by).toFixed(3)}`;
}
/** Both sides of a path, all the way around. */
const strip = (points: number[][], by: number) =>
  `M${points.map((_, i) => beside(points, i, by)).join("L")}L${points.map((_, i) => beside(points, i, -by)).reverse().join("L")}z`;

/** Water from its top, at 0, down past the bottom of the table. The waves slide along by one of them and start again. */
const tideHtml = (() => {
  const wave = SHORE / 4;
  const top = (high: number) => `M0 0${`q${wave / 4} ${-high} ${wave / 2} 0t${wave / 2} 0`.repeat(5)}`;
  return `<svg viewBox="0 0 ${SHORE} ${HEIGHT}" aria-hidden="true">
    <linearGradient id="pb-sea-depth" x1="0" y1="0" x2="0" y2="1"><stop class="near"/><stop class="far" offset=".65"/></linearGradient>
    <path class="foam back" d="${top(-0.2)}" transform="translate(0 .24)"/>
    <g><path fill="url(#pb-sea-depth)" d="${top(0.2)}V${HEIGHT}H0z"/><path class="foam" d="${top(0.2)}"/></g></svg>`;
})();

/** A ramp: its two rails, the ties between them, and a floor that's solid at its mouth and fades as it rises. */
function rampHtml(points: number[][], which: number) {
  const rail = (by: number) => points.map((_, i) => beside(points, i, by)).join("L");
  const ties = points.map((_, i) => i).filter((i) => i % 8 === 4);
  const [[x1, y1], [x2, y2]] = [points[0], points[RAMP_FLOOR]];
  // It starts on the table, so its shadow parts from it as it rises.
  const shadow = points.map(([x, y], i) => FALLS.map((n, axis) => [x, y][axis] + n * RAMP_HEIGHT * Math.min(1, i / RAMP_RISE)));
  return `<linearGradient id="pb-rise-${which}" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"><stop offset=".55"/><stop offset="1" stop-opacity="0"/></linearGradient>
    <path class="shadow" d="${strip(shadow, RAIL)}"/>
    <path class="floor" fill="url(#pb-rise-${which})" d="${strip(points.slice(0, RAMP_FLOOR + 1), RAIL)}"/>
    <path class="tie" d="${ties.map((i) => `M${beside(points, i, RAIL)}L${beside(points, i, -RAIL)}`).join("")}"/>
    <path class="rail" d="M${rail(RAIL)}M${rail(-RAIL)}"/>`;
}

/** The openings in the table that a tunnel's ball shows through. It's open at both ends. */
function tunnelHtml(tunnels: { points: number[][]; openings: [number, number][] }[], balls: number) {
  const slots = tunnels.flatMap(({ points, openings }) => {
    const far = [0];
    points.slice(1).forEach(([x, y], i) => far.push(far[i] + Math.hypot(x - points[i][0], y - points[i][1])));
    return openings.map(([from, to]) => ({ points: from === to ? [points[far.findIndex((f) => f >= from)]] : points.filter((_, i) => far[i] >= from && far[i] <= to), start: from === 0, end: to >= far[far.length - 1] }));
  });
  const outline = (slot: (typeof slots)[0], past = 0) => {
    const { points, start, end } = slot;
    const last = points.length - 1;
    if (!last) return `M${points[0][0] - PORTHOLE} ${points[0][1]}a${PORTHOLE} ${PORTHOLE} 0 0 0 ${2 * PORTHOLE} 0a${PORTHOLE} ${PORTHOLE} 0 0 0 ${-2 * PORTHOLE} 0z`;
    const beyond = ([x, y]: number[], [px, py]: number[]) => [x + ((x - px) / Math.hypot(x - px, y - py)) * past, y + ((y - py) / Math.hypot(x - px, y - py)) * past];
    const all = [...(start && past ? [beyond(points[0], points[3])] : []), ...points, ...(end && past ? [beyond(points[last], points[last - 3])] : [])];
    const side = (by: number) => all.map((_, i) => beside(all, i, by));
    const cap = (open: boolean) => (open ? "L" : `A${SLOT} ${SLOT} 0 0 0 `);
    return `M${side(SLOT).join("L")}${cap(end)}${side(-SLOT).reverse().join("L")}${cap(start)}${side(SLOT)[0]}`;
  };
  const [deepX, deepY] = FALLS.map((n) => n * PIT_DEPTH);
  const shades = slots.map((slot, i) => {
    const [out, into] = slot.start ? [slot.points[0], slot.points[slot.points.length - 1]] : [slot.points[slot.points.length - 1], slot.points[0]];
    return slot.start || slot.end
      ? `<linearGradient id="pb-shade-${i}" gradientUnits="userSpaceOnUse" x1="${out[0]}" y1="${out[1]}" x2="${into[0]}" y2="${into[1]}"><stop stop-opacity="0"/><stop offset=".6"/></linearGradient>
        <mask id="pb-fade-${i}" maskUnits="userSpaceOnUse" x="0" y="0" width="${WIDTH}" height="${HEIGHT}"><path fill="url(#pb-shade-${i})" d="${outline(slot, 0.4)}"/></mask>`
      : "";
  });
  return `<svg class="pb-slots" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">
      <defs>${shades.join("")}<clipPath id="pb-openings" clipPathUnits="objectBoundingBox"><path transform="scale(${1 / WIDTH} ${1 / HEIGHT})" d="${slots.map((s) => outline(s, 0.4)).join("")}"/></clipPath></defs>
      ${slots
        .map((s, i) => {
          const d = outline(s);
          // The edge nearest the light is over the floor below, so its shadow is inside.
          return `<clipPath id="pb-slot-${i}"><path d="${d}"/></clipPath>
            <g clip-path="url(#pb-slot-${i})"${shades[i] && ` mask="url(#pb-fade-${i})"`}><path d="${d}"/><path class="deep" d="M0 0H${WIDTH}V${HEIGHT}H0z${outline(s, 0.4)}" transform="translate(${deepX} ${deepY})"/></g>`;
        })
        .join("")}</svg>
    <div class="pb-below">${"<i></i>".repeat(balls)}</div>
    <svg class="pb-rims" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">${slots
      .map((s) => {
        const d = outline(s);
        // The side that a ball goes in or out of has no rim.
        if (!s.start && !s.end) return `<path d="${d}"/>`;
        const side = (by: number) => s.points.map((_, i) => beside(s.points, i, by));
        const [near, off] = [side(SLOT), side(-SLOT)];
        return s.start ? `<path d="M${near.join("L")}A${SLOT} ${SLOT} 0 0 0 ${off.reverse().join("L")}"/>` : `<path d="M${near.reverse().join("L")}A${SLOT} ${SLOT} 0 0 1 ${off.join("L")}"/>`;
      })
      .join("")}</svg>`;
}

/** Everything on the table, in the order it's stacked. */
function boardHtml(game: Pinball, { id, arrows, banks = [], jobs, tunnels, solids }: TableLook) {
  const slings = groups(game.slings(), 6);
  const [machine] = groups(game.machine(), 4);
  const ramps = Array.from({ length: game.ramps }, (_, i) => groups(game.ramp(i), 2));
  // Where to send the ball for a job: in front of each ramp, and wherever the table says for the holes.
  const goals = [
    ...ramps.map(([[x, y], [nx, ny]]) => {
      const length = Math.hypot(nx - x, ny - y);
      const way = [(nx - x) / length, (ny - y) / length];
      return [GOAL_RAMP, x - way[0] * 0.75, y - way[1] * 0.75, (Math.atan2(way[0], -way[1]) * 180) / Math.PI];
    }),
    ...banks.map((at) => [GOAL_BANK, ...at]),
    ...(machine ? [[GOAL_DIVE, machine[3], machine[1] + HEIGHT * machine[2] + 0.75, 0]] : []),
    ...arrows.map(([x, y, turn = 0], i) => [GOAL_HOLE + i, x, y, turn]),
  ];
  const { symbols, art } = drawing(id);
  const pieces = jobs.map((j, i) => art(`piece-${i}`, `<svg viewBox="0 0 48 48"><path d="${j.shape}"/></svg>`, "0 0 48 48"));
  const [walls, arcs, gates, drops] = [groups(game.lines(), 4), groups(game.arcs(), 5), groups(game.gates(), 4), groups(game.drops(), 4)];
  const lights = groups(game.lights(), 3);
  const vegs = groups(game.vegs(), 5);
  const geode = [...game.geode()];
  const pinwheels = groups(game.pinwheels(), 4);
  const lines = walls.map(line).join("") + arcs.map(arc).join("");
  const sides = slings.flatMap(([ax, ay, bx, by, cx, cy]) => [[ax, ay, bx, by], [bx, by, cx, cy], [cx, cy, ax, ay]]);
  const edges = lines + sides.map(line).join("");
  const bellows = groups(game.bellows(), 2)
    .map(([x, y]) => `<div class="pb-bellows" style="left:${u(x)};top:${u(y)};--way:${x < WIDTH / 2 ? 1 : -1}">
      <div class="pb-air">${chevrons}</div><div class="pb-bag"><i></i>${art("bag", "", "0 0 66 120")}</div>${art("cap", "", "0 0 66 120")}${art("base", "", "0 0 66 120")}</div>`)
    .join("");
  // It covers the floor and the walls, and what there is to hit stands out of it.
  const tide = `<div class="pb-tide" style="width:${u(SHORE)}">${tideHtml}</div>${bellows}<div class="pb-splashes" aria-hidden="true"></div>`;
  return `${symbols}
    ${art("floor", "", `0 0 ${WIDTH} ${HEIGHT}`)}
    <div class="pb-heat">${art("heat", "", `0 0 ${WIDTH} ${HEIGHT}`)}</div>
    <svg class="pb-shades" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">
      <linearGradient id="pb-lamp" x1="0" y1="0" x2=".7" y2="1"><stop class="near"/><stop class="mid" offset=".45"/><stop class="far" offset="1"/></linearGradient>
      <path class="lamp" d="M0 0H${WIDTH}V${HEIGHT}H0z"/>
      <g class="cast">
        ${[...walls, ...sides].map((l) => lineCast(l, WALL_HEIGHT)).join("")}${arcs.map((a) => arcCast(a, WALL_HEIGHT)).join("")}
        ${drops.map((l) => `<path class="part target" transform="translate(${cast(PART_HEIGHT)})" d="${line(l)}"/>`).join("")}
        ${vegs
          .map(([x, y, half, r, turn]) => `<path class="veg" stroke-width="${2 * r}" transform="translate(${cast(VEG_HEIGHT)}) translate(${x} ${y}) rotate(${turn})" d="M${r - half} 0H${(half - r).toFixed(3)}"/>`)
          .join("")}
        ${groups(game.spinners(), 4).map(([ax, ay, bx, by]) => `<path class="part" transform="translate(${cast(PART_HEIGHT)})" d="${line([ax + (bx - ax) * 0.16, ay, bx - (bx - ax) * 0.16, by])}"/>`).join("")}
        ${geode.length ? `<circle class="solid" r="${geode[2]}" transform="translate(${cast(GEODE_HEIGHT)}) translate(${geode[0]} ${geode[1]})"/>` : ""}
        ${lights.map(([x, y, r], i) => `<g class="solid" transform="translate(${cast(LIGHT_HEIGHT)}) translate(${x} ${y}) scale(${r / 50})">${symbols.includes(`id="pb-shape-${i}"`) ? `<use href="#pb-shape-${i}"/>` : `<circle r="50"/>`}</g>`).join("")}
      </g>
    </svg>
    ${art("solids", `<svg class="pb-art pb-solids" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true"><path d="${solids}${slings.map(([ax, ay, bx, by, cx, cy]) => `M${ax} ${ay}L${bx} ${by}L${cx} ${cy}z`).join("")}"/></svg>`, `0 0 ${WIDTH} ${HEIGHT}`)}
    ${tunnelHtml(ramps.flatMap((points, i) => (tunnels[i] ? [{ points, openings: tunnels[i] }] : [])), game.most)}
    ${game.tidal ? "" : bellows}
    ${gates.map(gateHtml).join("")}
    <svg class="pb-table" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">
      <path class="wall" d="${edges}"/>
      <path class="edge" transform="translate(-.027 -.035)" d="${edges}"/>
    </svg>
    ${game.tidal ? tide : ""}
    ${groups(game.lanes(), 4).map((l) => `<div class="pb-lane" style="${along(l)}">${chevrons}</div>`).join("")}
    ${machine ? `<div class="pb-door" style="left:${u(machine[3] - DOOR)};top:${u(machine[1] + HEIGHT * machine[2])};width:${u(2 * DOOR)}"></div>` : ""}
    ${goals.map(([goal, x, y, turn]) => `<div class="pb-goal" data-goal="${goal}" style="${box(x, y, 0.3)};rotate:${turn}deg"><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M6 1.2L11 10.6H1z"/></svg></div>`).join("")}
    ${groups(game.rolls(), 3).map(([x, y]) => `<div class="pb-roll" style="${box(x, y, 0.2)}"><i></i></div>`).join("")}
    ${groups(game.holes(), 2).map(([x, y], i) => `<div class="pb-hole" style="${box(x, y, 0.36)}"><div>${art(`hole-${i}`, "<i></i>")}</div></div>`).join("")}
    ${vegs.map((v, i) => vegHtml(v, i, art)).join("")}
    ${geode.length ? geodeHtml(geode, art) : ""}
    ${pinwheels.map((p, i) => pinwheelHtml(p, i, art)).join("")}
    <div class="pb-job" aria-hidden="true"><p></p>${pieces.map((p) => `<div>${p}</div>`).join("")}</div>
    ${jobs.length ? `<div class="pb-made" aria-hidden="true">${pieces.join("")}</div>` : ""}
    ${game.lights().length ? `<div class="pb-next" aria-hidden="true">${MULTIPLIERS.map((n) => `<b>×${n}</b>`).join("")}</div>` : ""}
    ${drops.map((l, i) => `<div class="pb-target" style="${along(l)}"><i>${art(`target-${i}`, "", `0 0 ${Math.round(Math.hypot(l[2] - l[0], l[3] - l[1]) * 100)} 20`)}</i></div>`).join("")}
    ${slings.map((l) => `<div class="pb-kicker" style="${along(l)}"><i></i></div>`).join("")}
    ${groups(game.bumpers(), 3)
      .map(([x, y, r], i) => `<div class="pb-bumper" style="${box(x, y, r)}"><div>${art(`bumper-${i}`, "<i></i>")}<span><b></b><b></b><b></b></span></div></div>`)
      .join("")}
    ${lights
      .map(([x, y, r], i) => `<div class="pb-light" style="${box(x, y, r)}"><div>${art(`light-${i}`, "<i></i>")}<span>${art(`lit-${i}`, "<b></b>")}</span></div></div>`)
      .join("")}
    ${groups(game.spinners(), 4).map((l) => `<div class="pb-spinner" style="${along(l)}"><i></i></div>`).join("")}
    <div class="pb-plunger"><i></i></div>
    <div class="pb-hint" aria-hidden="true"><svg viewBox="0 0 12 16"><path d="M6 1.5V14M1.5 9.5L6 14l4.5-4.5"/></svg></div>
    <div class="pb-nudges" aria-hidden="true"><i></i><i></i></div>
    <div class="pb-grace" aria-hidden="true">${icons.undo}</div>
    ${groups(game.flippers(), 3)
      .map(([x, y]) => `<svg class="pb-flipper-cast" style="left:${u(x)};top:${u(y)}" viewBox="0 0 1 1" aria-hidden="true"><path d="${flipperPath}"/></svg>`)
      .join("")}
    ${groups(game.flippers(), 3)
      .map(([x, y]) => `<svg class="pb-flipper" style="left:${u(x)};top:${u(y)}" viewBox="0 0 1 1" aria-hidden="true"><path d="${flipperPath}"/><circle r="0.11"/></svg>`)
      .join("")}
    ${pinwheels.length ? `<div class="pb-aim" aria-hidden="true">${chevrons}</div>` : ""}
    ${`<div class="pb-ball"></div>`.repeat(game.most)}
    <svg class="pb-ramps" viewBox="0 0 ${WIDTH} ${HEIGHT}" aria-hidden="true">${ramps.map((points, i) => (tunnels[i] ? "" : rampHtml(points, i))).join("")}</svg>
    <div class="pb-gains" aria-hidden="true"></div>`;
}

/** Where the view is: its top left corner on the table, and how much bigger it makes things. */
interface View {
  x: number;
  y: number;
  times: number;
}
const WHOLE: View = { x: 0, y: 0, times: 1 };
/** Partway from one view to another, as if going straight there. */
function between(from: View, to: View, share: number): View {
  const times = from.times * (to.times / from.times) ** share;
  // How much of the way across goes with how wide the view is.
  const moved = from.times === to.times ? share : (1 / from.times - 1 / times) / (1 / from.times - 1 / to.times);
  return { x: from.x + (to.x - from.x) * moved, y: from.y + (to.y - from.y) * moved, times };
}

/** What a ball here does to a gate: holds it open on its way through, or pushes it shut from the other side. */
function pushed([ax, ay, bx, by]: number[], x: number, y: number, open: boolean) {
  const length = Math.hypot(bx - ax, by - ay);
  const [dx, dy] = [(bx - ax) / length, (by - ay) / length];
  const [far, out] = [(x - ax) * dx + (y - ay) * dy, (x - ax) * dy - (y - ay) * dx];
  if (far < 0 || far > length || out < -GATE_NEAR || out > GATE_PAST) return "";
  return open || out < GATE_STOPS ? "open" : "shut";
}

export function mountPinball(root: HTMLElement): () => void {
  const load = (key: string, table?: number) => {
    try {
      const saved = Pinball.load(fromB64(localStorage.getItem(key) ?? ""));
      return table === undefined || saved?.table === table ? saved : undefined;
    } catch {
      return undefined;
    }
  };
  /** Each table keeps its own game. */
  const begin = (table: number) => load(`${SAVE_KEY}.${table}`, table) ?? new Pinball(table, ...randomSeed());
  const setAside = () => store(`${SAVE_KEY}.${game.table}`, toB64(game.save()));
  let game = load(SAVE_KEY) ?? begin(themeTable());
  // The theme may have changed since.
  if (game.table !== themeTable()) {
    setAside();
    game.free();
    game = begin(themeTable());
  }

  root.innerHTML = `
    <main class="screen game pinball">
      <div class="topbar">
        <button class="btn ghost" data-act="home" aria-label="Back to games">${icons.back}</button>
        <h1>Pinball</h1>
        <button class="btn" data-act="restore" hidden>Restore last game</button>
        <button class="btn ghost" data-act="pause"></button>
        <button class="btn ghost" data-act="options" aria-label="Options" title="Options">${icons.options}</button>
        ${appearanceButton}
      </div>
      <div class="pb-play">
        <div class="pb-status">
          <div>
            <p class="pb-points"></p>
            <p class="pb-times"></p>
          </div>
          <p class="pb-balls" role="img"></p>
        </div>
        <div class="pb-cabinet">
          <div class="pb-frame" role="application" tabindex="0" aria-label="Pinball table">
            <div class="pb-world"></div>
            <div class="pb-veil"><span>${icons.play}</span></div>
            <div class="pb-over"></div>
          </div>
        </div>
      </div>
      <p class="sr-only announce" aria-live="polite"></p>
      ${optionsHtml(
        OPTIONS,
        `<button class="btn" data-act="restart">Start over</button>`,
        KEYS,
      )}
    </main>`;

  const $ = <T extends HTMLElement>(sel: string) => root.querySelector<T>(sel)!;
  const screen = $(".pinball");
  const area = $(".pb-play");
  const outside = $(".pb-frame");
  const world = $(".pb-world");
  const cabinet = $(".pb-cabinet");
  const pointsEl = $(".pb-points");
  const timesEl = $(".pb-times");
  const ballsEl = $(".pb-balls");
  const pauseBtn = $<HTMLButtonElement>(`[data-act="pause"]`);
  const restartBtn = $<HTMLButtonElement>(`[data-act="restart"]`);
  const restoreBtn = $<HTMLButtonElement>(`[data-act="restore"]`);
  const dialog = $<HTMLDialogElement>(".options");
  const announce = (text: string) => ($(".announce").textContent = text);
  const options = loadOptions(OPTIONS_KEY, OPTIONS);

  /** Everything on the table that changes. */
  const find = (board: HTMLElement) => {
    const $ = <T extends HTMLElement>(sel: string) => board.querySelector<T>(sel)!;
    const all = (sel: string) => [...board.querySelectorAll<HTMLElement>(sel)];
    return {
      balls: all(".pb-ball"),
      below: all(".pb-below i"),
      plunger: $(".pb-plunger"),
      heat: $(".pb-heat"),
      gains: $(".pb-gains"),
      flippers: all(".pb-flipper"),
      casts: all(".pb-flipper-cast"),
      targetCasts: all(".cast .target"),
      vegs: all(".pb-veg"),
      vegCasts: all(".cast .veg"),
      geode: board.querySelector<HTMLElement>(".pb-geode"),
      pinwheels: all(".pb-pinwheel > div"),
      whirls: all(".whirl"),
      aim: board.querySelector<HTMLElement>(".pb-aim"),
      bumpers: all(".pb-bumper > div"),
      kickers: all(".pb-kicker i"),
      lights: all(".pb-light > div"),
      targets: all(".pb-target"),
      gates: all(".pb-gate"),
      rolls: all(".pb-roll"),
      holes: all(".pb-hole > div"),
      goals: all(".pb-goal"),
      job: $(".pb-job"),
      pieces: all(".pb-job > div"),
      made: all(".pb-made svg"),
      next: all(".pb-next b"),
      spinners: all(".pb-spinner i"),
      lanes: all(".pb-lane svg"),
      bellows: all(".pb-bellows"),
      nudges: all(".pb-nudges i"),
      tide: board.querySelector<HTMLElement>(".pb-tide"),
      splashes: board.querySelector<HTMLElement>(".pb-splashes"),
      door: board.querySelector<HTMLElement>(".pb-door"),
    };
  };
  /** A table that's on the screen: the one the game is on, or the little machine on it. */
  interface Board {
    small: boolean;
    el: HTMLElement;
    els: ReturnType<typeof find>;
    /** Where each flipper turns, and 1 if it's on the right. */
    flippers: number[][];
    gates: number[][];
  }
  let boards: Board[] = [];
  /** The main one's. */
  let board: HTMLElement;
  let els: ReturnType<typeof find>;
  let lights: number[][] = [];
  let pinwheels: number[][] = [];
  /** How far around each pinwheel last was, in degrees. */
  let whirled: number[] = [];
  /** The last game, if it was left partway by starting over. */
  let last: Uint8Array | undefined;

  /** Only while the ball is in motion: at rest, there's nothing to pause. */
  let paused = !game.waiting;
  /** How far back the plunger is, from 0 to 1. */
  let pull = 0;

  /** Put a game's table on the screen. A ball in motion waits to be resumed. */
  function show() {
    const look = TABLES[game.table];
    outside.className = `pb-frame pb-look ${look.id}`;
    world.innerHTML = "";
    boards = [look, look.small].flatMap((look, i) => {
      if (!look) return [];
      const small = i === 1;
      game.look(small);
      const el = document.createElement("div");
      el.className = `pb-board pb-look ${look.id}`;
      el.classList.toggle("small", small);
      el.innerHTML = boardHtml(game, look);
      world.append(el);
      return [{ small, el, els: find(el), flippers: groups(game.flippers(), 3), gates: groups(game.gates(), 4) }];
    });
    game.look(false);
    ({ el: board, els } = boards[0]);
    lights = groups(game.lights(), 3);
    pinwheels = groups(game.pinwheels(), 4);
    settle();
    whirled = [...game.whirled()];
    paused = !game.waiting;
    pull = 0;
    shown = -1;
    asked = "";
    paint();
    takePicture();
    persist();
  }

  /** The points last put on the screen. */
  let shown = -1;
  function paintPoints() {
    const text = game.points.toLocaleString();
    const reels = !!TABLES[game.table].reels;
    pointsEl.classList.toggle("reels", reels);
    if (!reels) pointsEl.textContent = text;
    else {
      const digits = String(game.points).padStart(REELS, "0");
      // A new game, or one more reel than there was: nothing to roll from.
      const fresh = shown < 0 || pointsEl.querySelectorAll("i").length !== digits.length;
      if (fresh) pointsEl.innerHTML = `<span class="sr-only"></span>${`<b aria-hidden="true"><i>${REEL}</i></b>`.repeat(digits.length)}`;
      pointsEl.firstElementChild!.textContent = text;
      pointsEl.querySelectorAll("i").forEach((el, i) => roll(el, Number(digits[i]), fresh));
    }
    shown = game.points;
  }
  /** Turn a reel to a digit. They only go forward, so 9 is followed by another 0. */
  function roll(el: HTMLElement, digit: number, fresh: boolean) {
    const from = Number(el.dataset.at);
    if (!fresh && digit === from) return;
    const at = (n: number) => `translateY(${(-n * 100) / REEL_DIGITS}%)`;
    el.dataset.at = String(digit);
    el.style.transform = at(digit);
    if (fresh || reducedMotion()) return;
    const turned = (digit - from + 10) % 10;
    el.animate([{ transform: at(from) }, { transform: at(from + turned) }], { duration: REEL_MS + REEL_STEP_MS * turned, easing: "cubic-bezier(.3, 0, .3, 1.25)" });
  }
  /** Only what moves, so it can run every frame. */
  function place() {
    for (const on of boards) {
      game.look(on.small);
      placeOn(on);
    }
    game.look(false);
    if (els.spinners.length) game.turned().forEach((t, i) => (els.spinners[i].style.transform = turnedBy(t)));
    if (els.aim) {
      game.whirled().forEach((degrees, i) => (els.whirls[i].style.transform = `rotate(${degrees.toFixed(1)}deg)`));
      const rider = groups(game.balls_at(), 3).find(([, , on]) => on === RIDING);
      els.aim.classList.toggle("on", !!rider);
      if (rider) aim(rider);
    }
    if (els.tide) {
      els.tide.style.transform = `translateY(${u(game.water)})`;
      paintAir();
    }
    els.plunger.style.transform = `translateY(${u(pull * PLUNGER_TRAVEL)})`;
    const { points, heat } = game;
    if (heat) timesEl.style.setProperty("--left", heat.toFixed(3));
    if (points !== shown) paintPoints();
    board.classList.toggle("grace", game.grace && !game.waiting);
    board.classList.toggle("ready", game.waiting && !game.over && !pull);
    mirror();
  }

  const turnedBy = (halves: number) => `scaleY(${reducedMotion() ? 1 : Math.cos(halves * Math.PI).toFixed(3)})`;

  /** What moves on every kind of table. */
  function placeOn({ small, el: board, els, flippers, gates }: Board) {
    // The little machine has no ball until one is shot into it.
    const balls = small && !game.inside ? [] : groups(game.balls_at(), 3).filter(([, , on]) => on !== INSIDE);
    els.balls.forEach((el, i) => {
      const [x, y, on] = balls[i] ?? [0, 0, FREE];
      const below = on in TABLES[game.table].tunnels;
      const high = on >= 0 && !below;
      el.style.transform = `translate(${u(x)}, ${u(y)}) scale(${high ? 1.12 : on === SUNK ? 0.84 : 1})`;
      el.classList.toggle("high", high);
      el.classList.toggle("gone", below || !balls[i]);
      els.below[i].classList.toggle("on", below);
      if (below) els.below[i].style.transform = `translate(${u(x)}, ${u(y)})`;
    });
    els.flippers.forEach((el, i) => {
      const right = flippers[i][2] === 1;
      const turned = `scaleX(${right ? -1 : 1}) rotate(${FLIPPER_REST - game.raised(right)}deg)`;
      el.style.transform = turned;
      els.casts[i].style.transform = `translate(${FALLS.map((n) => u(n * FLIPPER_HEIGHT)).join()}) ${turned}`;
    });
    if (small) game.turned().forEach((t, i) => (els.spinners[i].style.transform = turnedBy(t)));
    gates.forEach((gate, i) => {
      const { classList } = els.gates[i];
      const pushes = balls.filter(([, , on]) => on === FREE).map(([x, y]) => pushed(gate, x, y, classList.contains("open")));
      classList.toggle("open", pushes.includes("open"));
      classList.toggle("shut", pushes.includes("shut") && !pushes.includes("open"));
    });
    const { nudges } = game;
    board.classList.toggle("nudged", nudges < els.nudges.length);
    els.nudges.forEach((el, i) => el.classList.toggle("on", nudges >= i + 1));
  }

  /* ---------- The little machine ---------- */
  // It's drawn full size and scaled down, so it's sharp once the view is in there. The machine in it is a picture
  // of the whole table, and going into that ends up on the table itself.
  let picture: HTMLElement | undefined;
  /** What the picture shows moving, and what on the table it copies. */
  let mirrored: [HTMLElement, HTMLElement][] = [];
  let zoom: { from: View; to: View; done: number; motion: Animation } | undefined;

  /** The view that's all little machine: the table's, or the one in that. */
  function into(deep: boolean): View {
    const [[x, y, size]] = groups(game.machine(), 4);
    if (!deep) return { x, y, times: 1 / size };
    game.look(true);
    const [[dx, dy, smaller]] = groups(game.machine(), 4);
    game.look(false);
    return { x: x + dx * size, y: y + dy * size, times: 1 / size / smaller };
  }
  const shrink = (el: HTMLElement, [x, y, size]: number[]) => (el.style.transform = `translate(${u(x)}, ${u(y)}) scale(${size})`);
  const seen = ({ x, y, times }: View) => `scale(${times}) translate(${u(-x)}, ${u(-y)})`;
  const see = (view: View) => (world.style.transform = view === WHOLE ? "" : seen(view));

  /** The picture as the table is now. */
  function takePicture() {
    const small = boards[1];
    if (!small) return;
    picture?.remove();
    picture = document.createElement("div");
    picture.className = "pb-picture";
    picture.append(...boards.map(({ el }) => el.cloneNode(true)));
    picture.querySelectorAll(".pb-gains > *, .pb-symbols").forEach((el) => el.remove());
    game.look(true);
    const where = [...game.machine()];
    game.look(false);
    shrink(picture, where);
    // And the one in that, which is only the drawings. It's too small for the rest to show.
    const tiny = board.cloneNode() as HTMLElement;
    tiny.className += " tiny";
    tiny.append(...[...board.children].filter((el) => el.matches(TINY)).map((el) => el.cloneNode(true)));
    shrink(tiny, where);
    picture.lastElementChild!.append(tiny);
    small.el.append(picture);
    const moving = ".pb-ball, .pb-flipper, .pb-flipper-cast, .pb-target, .pb-door";
    const copies = picture.firstElementChild!.querySelectorAll<HTMLElement>(moving);
    mirrored = [...board.querySelectorAll<HTMLElement>(moving)].map((el, i) => [el, copies[i]]);
  }
  /** On its way into the picture, the view shows the ball that's already moving on the table. */
  function mirror() {
    if (!zoom || zoom.to.times <= into(false).times) return;
    for (const [el, copy] of mirrored) {
      copy.style.transform = el.style.transform;
      copy.setAttribute("class", el.getAttribute("class")!);
    }
  }

  /** The view goes straight to wherever the ball is. */
  function settle() {
    zoom?.motion.cancel();
    zoom = undefined;
    world.classList.remove("zooming");
    if (boards[1]) {
      shrink(boards[1].el, [...game.machine()]);
      takePicture();
    }
    world.classList.toggle("inside", game.inside);
    see(game.inside ? into(false) : WHOLE);
  }
  /** And this goes there gradually. */
  function travel(from: View, to: View) {
    if (reducedMotion()) {
      settle();
      world.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 250 });
      return;
    }
    zoom?.motion.cancel();
    world.classList.add("zooming");
    world.classList.remove("inside");
    // The browser draws an animation as sharp as its closest view. Changing it every frame would only stretch the first one.
    const frames = Array.from({ length: ZOOM_FRAMES + 1 }, (_, i) => i / ZOOM_FRAMES).map((done) => ({ transform: seen(between(from, to, done * done * (3 - 2 * done))) }));
    zoom = { from, to, done: 0, motion: world.animate(frames, { duration: ZOOM * 1000, fill: "forwards" }) };
  }
  /** Another frame of that. Returns how fast the ball goes meanwhile. */
  function zoomOn(seconds: number) {
    if (!zoom) return 1;
    zoom.done = Math.min(1, zoom.done + seconds / ZOOM);
    const { done } = zoom;
    if (done === 1) settle();
    return ZOOM_SLOWS + (1 - ZOOM_SLOWS) * done ** 3;
  }

  /** The mark for where a ball on a pinwheel would fly off to, if it were let go now. */
  function aim([x, y]: number[]) {
    const [cx, cy, , way] = pinwheels.find(([px, py, r]) => Math.hypot(x - px, y - py) <= r)!;
    const out = Math.hypot(x - cx, y - cy) || 1;
    const [dx, dy] = [(-(y - cy) / out) * way, ((x - cx) / out) * way];
    els.aim!.style.transform = `translate(${u(x + dx * AIM)}, ${u(y + dy * AIM)}) rotate(${Math.atan2(dx, -dy)}rad)`;
  }

  /** A pinwheel ticks as each of its vanes goes by. */
  function tick(seconds: number) {
    game.whirled().forEach((degrees, i) => {
      const gap = 360 / VANES;
      const gone = Math.abs(degrees - whirled[i]);
      if (Math.floor(Math.abs(degrees) / gap) !== Math.floor(Math.abs(whirled[i]) / gap)) sound("tick", { which: i, hard: Math.min(1, Math.min(gone, 360 - gone) / Math.max(seconds, 0.001) / FASTEST_WHIRL) });
      whirled[i] = degrees;
    });
  }

  function paintAir() {
    game.air().forEach((air, i) => {
      els.bellows[i].classList.toggle("full", air === 1);
      els.bellows[i].classList.toggle("blowing", air === 2);
    });
  }

  /** What only changes when something happens. */
  function paintTable() {
    const times = game.over ? 1 : game.times;
    game.glow().forEach((lit, i) => {
      els.lights[i].style.setProperty("--lit", String(lit));
      els.lights[i].classList.toggle("on", lit === 1);
    });
    paintAir();
    const [down, rolled] = [game.down(), game.rolled()];
    [els.targets, els.targetCasts].forEach((all) => all.forEach((el, i) => el.classList.toggle("down", down[i] === 1)));
    const there = game.pieces();
    [els.vegs, els.vegCasts].forEach((all) => all.forEach((el, i) => el.classList.toggle("gone", !there[i])));
    if (els.geode) {
      const { cracked } = game;
      els.geode.classList.toggle("open", cracked === 1);
      els.geode.querySelectorAll(".crack").forEach((el, i) => el.classList.toggle("on", cracked * CRACKS >= i + 1));
    }
    els.rolls.forEach((el, i) => el.classList.toggle("on", rolled[i] === 1));
    board.dataset.level = String(game.level);
    paintJob();
    paintSmall();
    boards.forEach(({ el }) => el.classList.toggle("hot", times > 1));
    els.next.forEach((el, i) => el.classList.toggle("on", times >= MULTIPLIERS[i]));
    timesEl.textContent = times > 1 ? `×${times}` : "";
    timesEl.classList.toggle("on", times > 1);
  }

  /** The little machine, and the ways into it and the one in that. */
  function paintSmall() {
    for (const { small, el, els } of boards) {
      if (!els.door) return;
      game.look(small);
      const { open } = game;
      els.door.classList.toggle("open", open);
      el.classList.toggle("open", open);
      if (!small) continue;
      const [down, rolled] = [game.down(), game.rolled()];
      [els.targets, els.targetCasts].forEach((all) => all.forEach((el, i) => el.classList.toggle("down", down[i] === 1)));
      els.rolls.forEach((el, i) => el.classList.toggle("on", rolled[i] === 1));
      // Every card has to be down, not only the ones in front, so an arrow is lit wherever there are some left.
      const sides = groups(game.drops(), 4).filter((_, i) => !down[i]).map(([ax, , bx]) => (ax === bx ? Math.sign(ax - WIDTH / 2) : 0));
      els.goals.forEach((el) => {
        const side = Number(el.dataset.goal) === GOAL_DIVE ? 0 : Math.sign(parseFloat(el.style.left) - 50);
        el.classList.toggle("on", sides.includes(side));
      });
      el.dataset.level = String(game.level);
    }
    game.look(false);
  }

  let asked = "";
  /** What's being made, what to do to it next, and where. */
  function paintJob() {
    const task = game.over ? [] : [...game.task()];
    const now = `${game.table} ${task}`;
    if (now === asked) return;
    asked = now;
    const [job, step, , left, goal] = task;
    const { steps } = TABLES[game.table];
    els.goals.forEach((el) => el.classList.toggle("on", Number(el.dataset.goal) === goal));
    board.classList.toggle("hammer", goal === GOAL_BUMPER);
    board.classList.toggle("chop", goal === GOAL_CHOP);
    board.classList.toggle("crack", goal === GOAL_GEODE);
    board.classList.toggle("spin", goal === GOAL_PINWHEEL);
    els.job.hidden = !task.length;
    if (!task.length) return;
    // Once they've all been made, it's around again.
    els.made.forEach((el, i) => {
      el.classList.toggle("on", i < game.jobs);
      el.classList.toggle("now", i === job);
    });
    els.job.classList.toggle("worked", step > 0);
    els.pieces.forEach((el, i) => (el.hidden = i !== job));
    els.job.querySelector("p")!.textContent = left > 1 ? `${steps[goal]} ${left}` : steps[goal];
  }

  function paint() {
    const { over, balls, waiting } = game;
    outside.classList.toggle("paused", paused);
    if (zoom) paused ? zoom.motion.pause() : zoom.motion.play();
    outside.classList.toggle("over", over);
    const [icon, label] = paused ? [icons.play, "Resume"] : [icons.pause, "Pause"];
    pauseBtn.disabled = waiting;
    pauseBtn.innerHTML = icon;
    pauseBtn.title = `${label} (Esc)`;
    pauseBtn.setAttribute("aria-label", label);
    const fresh = waiting && !game.points && balls === BALLS;
    restartBtn.disabled = fresh;
    restoreBtn.hidden = !(fresh && last);
    ballsEl.innerHTML = "<i></i>".repeat(balls);
    ballsEl.setAttribute("aria-label", `${balls} ${balls === 1 ? "ball" : "balls"}`);
    if (over) summarize();
    paintTable();
    place();
  }

  /** The game that's just been played. */
  function summarize() {
    const facts = [
      ["Best ball", game.best_ball.toLocaleString()],
      ["Longest run", `${game.best_run} ${game.best_run === 1 ? "hit" : "hits"}`],
    ];
    if (lights.length) facts.push([TABLES[game.table].lit, String(game.lit)]);
    if (TABLES[game.table].jobs.length) facts.push([TABLES[game.table].made, String(game.jobs)]);
    if (game.geode().length) facts.push(["Geodes opened", String(game.opened)]);
    $(".pb-over").innerHTML = `<p>${game.points.toLocaleString()} <small>points</small></p>
      <dl>${facts.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join("")}</dl>
      <button class="btn" data-act="again">Play again</button>`;
  }

  /** Something kicked the ball. It swells rather than lights up, so quick hits don't flash. */
  function swell(el: HTMLElement, to: string) {
    if (!reducedMotion()) el.animate([{ transform: to }, { transform: "none" }], { duration: 180, easing: "ease-out" });
  }

  /** A piece was chopped: what's left of it comes apart along the cut. */
  function split(which: number) {
    const [first, piece] = [which - (which % PIECES.length), which % PIECES.length];
    if (reducedMotion() || 2 * piece + 2 >= PIECES.length) return;
    [-1, 1].forEach((way, i) => {
      const el = els.vegs[first + 2 * piece + 1 + i].firstElementChild!;
      el.animate([{ transform: `translateX(${u(-0.05 * way)})` }, { transform: `translateX(${u(0.06 * way)})`, offset: 0.5 }, { transform: "none" }], { duration: 220, easing: "ease-out" });
    });
  }

  let gains: { el: HTMLElement; x: number; y: number }[] = [];
  let savedAt = 0;
  function persist() {
    savedAt = performance.now();
    store(SAVE_KEY, toB64(game.save()));
  }

  /** The points something made, rising from where it is. They take the place of any that are in the way. */
  function gain(points: number, x: number, y: number, { els } = boards[0]) {
    if (!points) return;
    gains = gains.filter((g) => {
      const clear = Math.abs(g.x - x) > GAIN_SIZE[0] || Math.abs(g.y - y) > GAIN_SIZE[1];
      if (!clear) g.el.remove();
      return clear && g.el.isConnected;
    });
    const el = document.createElement("p");
    el.textContent = `+${points.toLocaleString()}`;
    el.style.left = u(Math.max(1.1, Math.min(8.1, x)));
    el.style.top = u(y);
    els.gains.append(el);
    gains.push({ el, x, y });
    const rise = reducedMotion() ? "none" : "translateY(-9cqw)";
    el.animate([{ opacity: 1 }, { opacity: 1, offset: 0.6 }, { opacity: 0, transform: rise }], { duration: 900, easing: "ease-out" }).onfinish = () => el.remove();
  }

  /** Where the ball went through the top of the water. */
  function splash(x: number, hard: number) {
    if (!els.splashes || reducedMotion()) return;
    const el = document.createElement("i");
    el.style.left = u(x);
    el.style.top = u(game.water);
    els.splashes.append(el);
    const wide = 1 + 1.6 * hard;
    el.animate([{ opacity: 1, transform: "scale(.4)" }, { opacity: 0, transform: `scale(${wide}, ${0.7 * wide})` }], { duration: 420, easing: "ease-out" }).onfinish = () => el.remove();
  }

  /* ---------- Games ---------- */
  function open(next: Pinball) {
    game.free();
    game = next;
    show();
    steer();
  }
  function restart() {
    last = game.over ? undefined : game.save();
    open(new Pinball(game.table, ...randomSeed()));
    announce("Started over");
  }
  function restore() {
    const old = last && Pinball.load(last);
    last = undefined;
    if (old) open(old);
  }
  /** The theme may have changed, and the table goes with it. */
  function change() {
    if (game.table === themeTable()) return;
    setAside();
    last = undefined;
    open(begin(themeTable()));
  }
  const themes = new MutationObserver(change);
  themes.observe(document.documentElement, { attributeFilter: ["data-theme"] });

  /* ---------- Time ---------- */
  let frameId = 0;
  let lastFrame = 0;
  let resumedAt = -Infinity;

  /** Keep frames coming while something is in motion. */
  function wake() {
    if (!frameId && !paused && (!game.still || keyPull)) frameId = requestAnimationFrame(frame);
    else if (!frameId) lastFrame = 0;
  }

  function frame(now: number) {
    frameId = 0;
    const seconds = lastFrame ? Math.min((now - lastFrame) / 1000, LONGEST_FRAME) : 0;
    lastFrame = now;
    if (!paused) {
      if (keyPull && game.waiting) pull = Math.min(1, pull + seconds / KEY_PULL);
      const ease = Math.min(1, 0.1 + Math.max(0, now - resumedAt) / EASE);
      const flying = !game.waiting;
      const events = game.advance(seconds * zoomOn(seconds) * ease * (options.slow ? SLOW : 1));
      // One hit can score for several things, all from one place. What the whole table made goes in the middle.
      const made: { points: number; x: number; y: number; inside: number }[] = [];
      for (let i = 0; i < events.length; i += EVENT) {
        const [what, which, hard, points, ex, ey, inside] = events.subarray(i, i + EVENT);
        const at = [ex, ey];
        happened(what, which, hard, points, at, boards[inside]);
        if (points < SHOWN_POINTS) continue;
        const [x, y] = what === What.Hot || what === What.Job ? [4.6, 12.7] : at;
        const near = made.find((m) => m.inside === inside && Math.abs(m.x - x) < 0.5 && Math.abs(m.y - y) < 0.5);
        if (near) near.points += points;
        else made.push({ points, x, y, inside });
      }
      made.forEach((m) => gain(m.points, m.x, m.y, boards[m.inside]));
      if (events.length || blowing) {
        blowing = game.air().includes(2);
        paintTable();
      }
      tick(seconds);
      if (flying && game.heat && Math.random() < seconds / SPARKS) sound("burning");
      if (flying && game.waiting) returned();
      if (flying && now - savedAt > SAVE_EVERY) persist();
    }
    place();
    wake();
  }

  /** The bellows are blowing, which ends without anything else happening. */
  let blowing = false;

  /** The two sounds a spinner makes in turn. */
  let spins = 0;
  const underWater = (x: number, y: number) => y > game.water && x < SHORE;
  const sound = (name: TableSound, hit?: Partial<Hit>) => playHit(TABLES[game.table].sounds, name, hit);

  function happened(what: What, which: number, hard: number, points: number, [x, y]: number[], { els, small }: Board) {
    const hit = { which, hard: Math.min(1, hard / HARDEST), run: game.run, under: underWater(x, y), small };
    switch (what) {
      case What.Bumper:
        sound("bumper", hit);
        swell(els.bumpers[which], "scale(1.22)");
        break;
      case What.Sling:
        sound("sling", hit);
        swell(els.kickers[which], "scaleY(2.6)");
        break;
      case What.Knock:
        if (hard > LOUD_KNOCK) sound("knock", hit);
        break;
      case What.Light:
        sound("light", { ...hit, high: game.glow()[which] });
        swell(els.lights[which], "scale(1.25)");
        break;
      case What.Drop:
        sound("drop", hit);
        break;
      case What.Bank:
        sound("bank", hit);
        break;
      case What.Chop:
        sound("chop", { ...hit, which: Math.floor(which / PIECES.length), high: which % PIECES.length });
        split(which);
        break;
      case What.Chopped:
        sound("chopped", hit);
        break;
      case What.Cleared:
        sound("cleared", hit);
        break;
      case What.Crack:
        sound("crack", { ...hit, high: game.cracked });
        swell(els.geode!.firstElementChild as HTMLElement, "scale(1.05)");
        break;
      case What.Open:
        sound("open", hit);
        announce(`Geode open. ${game.most} balls`);
        break;
      case What.Crystal:
        sound("crystal", hit);
        swell(els.geode!.firstElementChild as HTMLElement, "scale(1.05)");
        break;
      case What.Emerge:
        sound("emerge", hit);
        break;
      case What.Gone:
        sound("gone", hit);
        if (game.balls_at().length === 3) announce("One ball");
        break;
      case What.Clack:
        sound("clack", hit);
        break;
      case What.Ride:
        sound("ride", hit);
        swell(els.pinwheels[which], "scale(1.06)");
        break;
      case What.Around:
        sound("around", hit);
        break;
      case What.Flung:
        sound("flung", hit);
        break;
      case What.Dive:
        sound("dive");
        travel(WHOLE, into(false));
        announce("In the little machine");
        break;
      case What.Surface:
        sound("surface");
        travel(into(false), WHOLE);
        announce("Back on the table");
        break;
      case What.Loop:
        sound("loop");
        takePicture();
        travel(into(false), into(true));
        announce("Through both machines");
        break;
      case What.Roll:
        sound("roll", hit);
        break;
      case What.Set:
        sound("set", hit);
        break;
      case What.Caught:
        sound("caught", hit);
        swell(els.holes[which], "scale(1.3)");
        break;
      case What.Thrown:
        sound("thrown", hit);
        break;
      case What.Climb:
        sound("climb", hit);
        break;
      case What.Ramp:
        sound("ramp", { ...hit, high: Math.round(points / (RAMP_POINTS * game.times)) });
        break;
      case What.Step: {
        sound("step", hit);
        const [, , , left, goal] = game.task();
        announce(`${TABLES[game.table].steps[goal]}${left > 1 ? ` ${left}` : ""}`);
        break;
      }
      case What.Job:
        sound("job", hit);
        swell(els.job, "scale(1.4)");
        announce(`${TABLES[game.table].jobs[which].name} finished`);
        break;
      case What.Extra:
        sound("extra");
        paint();
        announce(`Another ball. ${game.balls} left`);
        break;
      case What.Spin:
        spins = 1 - spins;
        sound("spin", { which: spins });
        break;
      case What.Lane:
        sound("lane", hit);
        swell(els.lanes[which], "translateY(-60%)");
        break;
      case What.Blown:
        sound("blown", hit);
        break;
      case What.Splash:
        sound("splash", hit);
        splash(x, hit.hard);
        break;
      case What.Hot:
        sound("hot");
        announce(`Everything scores ${game.times} times as much`);
        break;
      case What.Cooled:
        sound("cooled");
        break;
      case What.Returned:
        sound("returned");
        announce("Ball returned");
        break;
      case What.Lost:
        sound(game.over ? "over" : "lost");
        announce(game.over ? `Game over. ${game.points.toLocaleString()} points` : `Ball lost. ${game.balls} left`);
        break;
    }
  }

  /** The ball is back on the plunger. */
  function returned() {
    // A finger that's already down pulls from where it is now, and a key has to be pressed again.
    presses.forEach((p) => (p.from = p.y));
    keyPull = false;
    paint();
    persist();
  }

  function launch() {
    const pulled = pull;
    pull = 0;
    if (pulled >= LEAST_PULL && game.launch(pulled)) {
      last = undefined;
      sound("launch", { hard: pulled });
      paint();
    }
    place();
    wake();
  }

  function pause() {
    if (paused || game.waiting) return;
    paused = true;
    announce("Paused");
    paint();
    persist();
  }
  function resume() {
    if (!paused) return;
    paused = false;
    lastFrame = 0;
    resumedAt = performance.now();
    announce("Resumed");
    steer();
    paint();
    wake();
  }

  /** Push the table: -1 for left, 1 for right, and 0 for up. */
  function nudge(way: number) {
    if (paused || !game.nudge(way)) return;
    sound("nudge", { small: game.inside });
    const to = way ? `translateX(${1.6 * way}%)` : "translateY(-1%)";
    if (!reducedMotion()) cabinet.animate([{ transform: "none" }, { transform: to, offset: 0.3 }, { transform: "none" }], { duration: 200, easing: "ease-out" });
  }

  /* ---------- Flippers ---------- */
  // Each half of the screen is a flipper, with as many fingers as it takes. While the ball waits,
  // dragging down pulls the plunger instead. While it's in motion, a flick nudges the table.
  interface Press {
    right: boolean;
    /** Where the pull is measured from. */
    from: number;
    y: number;
    pulling: boolean;
    /** Where the finger was a moment ago, and when. None once it has flicked. */
    lately?: { x: number; y: number; at: number };
  }
  const presses = new Map<number, Press>();
  const held = { ArrowLeft: false, ArrowRight: false };
  let keyPull = false;
  const up = [false, false];

  /** Tell the game which flippers are held. */
  function steer() {
    [false, true].forEach((right, i) => {
      const now = held[right ? "ArrowRight" : "ArrowLeft"] || [...presses.values()].some((p) => p.right === right && !p.pulling);
      if (now && !up[i]) {
        const [x, y] = game.balls_at();
        sound("flip", { which: i, under: underWater(x, y), small: game.inside });
      }
      up[i] = now;
      game.flip(right, now);
    });
    wake();
  }

  area.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || game.over || (e.target as Element).closest("button")) return;
    area.setPointerCapture(e.pointerId);
    const r = outside.getBoundingClientRect();
    presses.set(e.pointerId, { right: e.clientX > r.left + r.width / 2, from: e.clientY, y: e.clientY, pulling: false, lately: { x: e.clientX, y: e.clientY, at: e.timeStamp } });
    if (paused) resume();
    else steer();
  });
  area.addEventListener("pointermove", (e) => {
    const press = presses.get(e.pointerId);
    if (!press) return;
    press.y = e.clientY;
    if (!game.waiting) return flick(press, e);
    if (paused) return;
    const down = press.y - press.from - PULL_STARTS;
    if (!press.pulling && down > 0 && ![...presses.values()].some((p) => p.pulling)) {
      press.pulling = true;
      steer();
    }
    if (!press.pulling) return;
    pull = Math.max(0, Math.min(1, down / ((PULL_LENGTH / WIDTH) * outside.clientWidth)));
    if (!frameId) place();
  });
  function flick(press: Press, e: PointerEvent) {
    if (!press.lately) return;
    if (e.timeStamp - press.lately.at > FLICK.soon) press.lately = { x: e.clientX, y: e.clientY, at: e.timeStamp };
    const [x, y] = [e.clientX - press.lately.x, e.clientY - press.lately.y];
    if (Math.hypot(x, y) < FLICK.far || y > Math.abs(x)) return;
    press.lately = undefined;
    nudge(Math.abs(x) > -y ? Math.sign(x) : 0);
  }
  function release(e: PointerEvent) {
    const press = presses.get(e.pointerId);
    if (!presses.delete(e.pointerId) || paused) return;
    steer();
    if (!press!.pulling) return;
    if (e.type === "pointercancel") pull = 0;
    launch();
  }
  area.addEventListener("pointerup", release);
  area.addEventListener("pointercancel", release);

  // Clicking controls shouldn't take focus: Space would then press the button again.
  $(".topbar").addEventListener("mousedown", (e) => e.preventDefault());

  screen.addEventListener("click", (e) => {
    const target = e.target as Element;
    if (target === dialog) return dialog.close(); // the backdrop
    if (target.closest("[data-appearance]")) return away();
    switch (target.closest<HTMLElement>("[data-act]")?.dataset.act) {
      case "home": location.hash = "#/"; break;
      case "options":
        away();
        dialog.showModal();
        break;
      case "close": dialog.close(); break;
      case "restart":
        dialog.close();
        restart();
        break;
      case "again": restart(); break;
      case "restore": restore(); break;
      case "pause": paused ? resume() : pause(); break;
    }
  });

  bindOptions(dialog, OPTIONS_KEY, options, () => {});

  /* ---------- Keyboard ---------- */
  function onKey(e: KeyboardEvent) {
    if (dialog.open || e.altKey || e.metaKey || e.ctrlKey) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (k === " " && (e.target as Element).closest?.("button")) return;
    if (!["ArrowLeft", "ArrowRight", "ArrowDown", "ArrowUp", "a", "d", " ", "Escape", "p"].includes(k)) return;
    e.preventDefault();
    if (e.repeat) return;
    if (k === "ArrowLeft" || k === "ArrowRight") {
      held[k] = true;
      if (paused) resume();
      else steer();
    } else if (k === "ArrowUp" || k === "a" || k === "d") {
      nudge(k === "a" ? -1 : k === "d" ? 1 : 0);
    } else if (k === "ArrowDown" || k === " ") {
      if (paused) return resume();
      if (game.over) return restart();
      keyPull = game.waiting;
      wake();
    } else if (paused) resume();
    else pause();
  }
  function onKeyUp(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      held[e.key] = false;
      if (!paused) steer();
    } else if ((e.key === "ArrowDown" || e.key === " ") && keyPull) {
      keyPull = false;
      launch();
    }
  }
  document.addEventListener("keydown", onKey);
  document.addEventListener("keyup", onKeyUp);

  /* ---------- Looking away ---------- */
  /** Nothing is held any more. If the ball is in motion, the flippers stay as they are until it is again. */
  function away() {
    presses.clear();
    held.ArrowLeft = held.ArrowRight = keyPull = false;
    pull = 0;
    pause();
    if (!paused) steer();
    place();
  }
  const onHidden = () => document.hidden && away();
  window.addEventListener("blur", away);
  window.addEventListener("pagehide", away);
  document.addEventListener("visibilitychange", onHidden);

  /* ---------- Start ---------- */
  show();
  if (!paused) steer();

  return () => {
    persist();
    themes.disconnect();
    cancelAnimationFrame(frameId);
    document.removeEventListener("keydown", onKey);
    document.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", away);
    window.removeEventListener("pagehide", away);
    document.removeEventListener("visibilitychange", onHidden);
    game.free();
  };
}
