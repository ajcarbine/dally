// Bubbles with faces: a set of six critters for each theme, and the crowd that brings a board of
// them to life. Like the other sets, the page holds one at a time, as the symbols `critter-1` to
// `critter-6`. A symbol has only the body. Its eyes are drawn here, one by one, because every
// copy of a symbol moves in step, and no two of these should. For pictures that hold still,
// `critter-still-1` to `critter-still-6` have the eyes too, so they change with the theme by themselves.
//
// In the .svg files, `data-eyes` lists each eye's middle and radius, and `data-lid` is the color
// of the lids. Three more are optional: `data-pupil` is how big the pupils are, where 1 fills the eye,
// `data-rest` is how far shut the eyes are at rest, and `data-tilt` slants the lids for a scowl, in
// degrees. They're © We Deftly LLC, all rights reserved: see LICENSE in this folder.
import "./critters.css";
import { themedSymbols, type ThemeName } from "../theme";

const files = import.meta.glob<string>("./critters-*.svg", { query: "?raw", import: "default", eager: true });

/** `last` names the last color. The first five are the same in every set. */
const SETS: Record<ThemeName, { file: string; last: string }> = {
  dalliance: { file: "monsters", last: "cyan" },
  amethyst: { file: "cave", last: "pink" },
  ember: { file: "fire", last: "pink" },
  ocean: { file: "sea", last: "pink" },
  sage: { file: "garden", last: "pink" },
};

/** False in a build without the artwork. */
export const hasCritters = Object.keys(files).length > 0;

interface Face {
  eyes: { x: number; y: number; r: number }[];
  lid: string;
  pupil: number;
  rest: number;
  tilt: number;
}
/** The faces of the set that's on the page, by color. */
let faces: Record<string, Face> = {};
let last = "";

themedSymbols((theme) => {
  const set = SETS[theme] ?? SETS.dalliance;
  const svg = files[`./critters-${set.file}.svg`] ?? "";
  last = set.last;
  faces = {};
  for (const [tag, color] of svg.matchAll(/<symbol id="critter-(\d)"[^>]*>/g)) {
    const data = (name: string, other = "") => tag.match(`data-${name}="([^"]+)"`)?.[1] ?? other;
    faces[color] = {
      lid: data("lid"),
      pupil: Number(data("pupil", "0.52")),
      rest: Number(data("rest", "0")),
      tilt: Number(data("tilt", "0")),
      eyes: data("eyes").split(",").map((eye) => {
        const [x, y, r] = eye.split(" ").map(Number);
        return { x, y, r };
      }),
    };
  }
  const drawn = Object.entries(faces).map(
    ([color, face]) => `<symbol id="critter-still-${color}" viewBox="-50 -50 100 100" overflow="visible"><g class="critter" style="--lid:${face.lid}">${body(color, face)}</g></symbol>`,
  );
  return `${svg}<svg>${drawn.join("")}</svg>`;
});

/** What to call a critter's color out loud, from 1. */
export const critterColor = (color: number) => ["", "orange", "yellow", "blue", "green", "purple", last][color];

/** How far a pupil can get from the middle of its eye. */
const reach = (face: Face) => 0.9 - face.pupil;

/** A critter calmly looking ahead, 100 across. */
function body(color: number | string, face: Face) {
  const eyes = face.eyes
    .map(({ x, y, r }) => `<g transform="translate(${x} ${y}) scale(${r})"><g class="eye"><circle class="ball" r="1"/><g class="pupil"><g transform="scale(${face.pupil})"><circle r="1"/><circle class="glint" cx="-.33" cy="-.38" r=".31"/></g></g><path class="lid" d="${lidPath(face.rest)}" transform="${slant(face, x)}"/></g></g>`)
    .join("");
  return `<use href="#critter-${color}" x="-50" y="-50" width="100" height="100"/>${eyes}`;
}

/** A slant for the lid of the eye at `x`: down to the middle of the face. It eases as the eyes close. */
function slant({ tilt }: Face, x: number, closing = 0) {
  return `rotate(${(-Math.sign(x) * tilt * (1 - closing)).toFixed(1)})`;
}

/**
 * One critter, as SVG, `size` across, with the same groups as `bubble`. `who` tells it from the
 * rest, so it stays itself when it's drawn again. `at` is where it is on the board, if whatever it's
 * drawn in has moved.
 */
export function critter(color: number, x: number, y: number, size: number, who: string | number, at: Point = { x, y }) {
  const face = faces[color];
  if (!face) return "";
  return `<g transform="translate(${x} ${y})"><g class="bubble"><g class="critter" style="--lid:${face.lid}" data-who="${who}" data-color="${color}" data-x="${at.x}" data-y="${at.y}" transform="scale(${size / 100})">${body(color, face)}</g></g></g>`;
}

/** One that never moves, drawn just as `bubble` would be. */
export const stillCritter = (color: number, x: number, y: number, size = 1) =>
  color ? `<use href="#critter-still-${color}" x="${x - size / 2}" y="${y - size / 2}" width="${size}" height="${size}"/>` : "";

/* ---------- The crowd ---------- */
// Everything below is in seconds, and in bubbles on the board. Inside an eye, 1 is its radius.

/** Somewhere to look, and for whoever is flying there, which way they're going. */
export interface Sight {
  x: number;
  y: number;
  dx?: number;
  dy?: number;
}
type Point = { x: number; y: number };

interface Eye {
  x: number;
  y: number;
  vx: number;
  vy: number;
  /** Googly eyes don't quite match. */
  spring: number;
  el: Element;
  pupil: Element;
  lid: Element;
  /** What was last drawn. */
  drawn: string;
}

interface Critter extends Point {
  color: string;
  face: Face;
  el: Element;
  eyes: Eye[];
  /** Where it's looking, from -1 to 1 each way. */
  gaze: Point;
  /** Seconds it takes to notice something. */
  slow: number;
  /** Typical seconds between blinks, and between glances elsewhere. */
  blinks: number;
  glances: number;
  /** Seconds without a move before its eyes droop, and then close. */
  droops: number;
  sleeps: number;
  /** How wide its eyes go, and how small its pupils, when alarmed. */
  wide: number;
  tiny: number;
  /** When it next does each of these. */
  look: number;
  blink: number;
  glance: number;
  alarm: number;
  kicks: { at: number; x: number; y: number }[];
  /** Until when it's staring at something else. */
  away: number;
  /** When the blink under way began. */
  shutting: number;
  /** From 0, open, to 1, shut, apart from blinks. */
  lid: number;
  /** From 0, calm, to 1. */
  fright: number;
  /** From 0, steady, to 1, just knocked. */
  loose: number;
}

const between = (a: number, b: number) => a + Math.random() * (b - a);
const now = () => performance.now() / 1000;
const BLINK = 0.26;
const still = matchMedia("(prefers-reduced-motion: reduce)");

/** The lid of an eye that's this far shut. The lash along its edge is its outline. */
function lidPath(shut: number) {
  if (shut < 0.04) return "";
  const y = -1 + 1.3 * shut;
  const x = Math.sqrt(1 - y * y);
  return `M${-x.toFixed(2)} ${y.toFixed(2)}A1 1 0 ${y > 0 ? 1 : 0} 1 ${x.toFixed(2)} ${y.toFixed(2)}Q0 ${(y + 0.5 * shut).toFixed(2)} ${-x.toFixed(2)} ${y.toFixed(2)}z`;
}

export class Crowd {
  private critters = new Map<string, Critter>();
  private sight: Sight | (() => Sight) | null = null;
  private stirred = now();
  private last = 0;
  private frame = 0;
  private timer = 0;
  private observer: MutationObserver;

  /** Looks after every critter drawn in `board`, now or later. */
  constructor(private board: Element) {
    // This runs before the browser next paints, so nobody is seen without a face.
    this.observer = new MutationObserver(() => this.meet());
    this.observer.observe(board, { childList: true, subtree: true });
    still.addEventListener("change", this.hold);
  }

  stop() {
    this.observer.disconnect();
    still.removeEventListener("change", this.hold);
    this.rest();
  }

  /** With reduced motion, everyone holds the look they have, eyes open. */
  private hold = () => {
    const t = now();
    for (const c of this.critters.values()) this.draw(c, t);
    this.wake();
  };

  /** Forget everyone, for a new board. */
  clear() {
    this.critters.clear();
    this.sight = null;
    this.stir();
  }

  /** The one that was `from` is now `to`, and the same as ever. `at` is where, if it isn't drawn there yet. */
  move(from: string | number, to: string | number, at?: Point) {
    const one = this.critters.get(String(from));
    if (!one) return;
    this.critters.delete(String(from));
    this.critters.set(String(to), Object.assign(one, at));
  }

  swap(a: string, b: string) {
    this.move(a, " ");
    this.move(b, a);
    this.move(" ", b);
  }

  /** The player did something, which wakes everyone in their own time. */
  stir() {
    this.stirred = now();
    this.wake();
  }

  /** Something to watch. Give a function if it's moving. */
  watch(sight: Sight | (() => Sight) | null) {
    const was = this.sight;
    this.sight = sight;
    if (!sight && !was) return;
    if (sight && was && typeof sight === "object" && typeof was === "object" && sight.x === was.x && sight.y === was.y) return;
    const t = now();
    for (const c of this.critters.values()) c.look = Math.min(c.look, t + c.slow * between(0.6, 1.4));
    this.wake();
  }

  /** Eyes go wide, starting after `delay` seconds. */
  alarm(who: number[], delay = 0) {
    const t = now() + delay;
    for (const cell of who) {
      const c = this.critters.get(String(cell));
      if (c) c.alarm = Math.min(c.alarm, t + between(0, 0.12));
    }
    this.wake();
  }

  /** All clear, for whoever is left. */
  calm() {
    for (const c of this.critters.values()) c.alarm = Infinity;
  }

  /** Something hit the board here. The nearest feel it first, and most. */
  bump(x: number, y: number, reach = 3) {
    const t = now();
    for (const c of this.critters.values()) {
      const [dx, dy] = [c.x - x, c.y - y];
      const far = Math.hypot(dx, dy);
      if (far > reach) continue;
      const hard = (1 - far / (reach + 0.5)) * between(8, 15);
      const turn = Math.atan2(dy, dx) + between(-0.6, 0.6);
      c.kicks.push({ at: t + far * 0.04, x: Math.cos(turn) * hard, y: Math.sin(turn) * hard });
    }
    this.wake();
  }

  /** Everything moved at once. */
  shake() {
    const t = now();
    for (const c of this.critters.values()) c.kicks.push({ at: t + between(0, 0.16), x: between(-5, 5), y: between(6, 13) * (Math.random() < 0.5 ? -1 : 1) });
    this.wake();
  }

  /** Match the critters to what's drawn. */
  private meet = () => {
    const met = new Map<string, Critter>();
    for (const el of this.board.querySelectorAll<SVGGElement>(".critter")) {
      const { who, color, x, y } = el.dataset as Record<string, string>;
      const known = this.critters.get(who);
      const c = known?.face === faces[color] ? known : this.born(color);
      met.set(who, c);
      if (c.el === el) continue;
      const parts = el.querySelectorAll(".eye");
      Object.assign(c, { el, x: Number(x), y: Number(y) });
      parts.forEach((part, i) => {
        const [pupil, lid] = [part.querySelector(".pupil")!, part.querySelector(".lid")!];
        const eye = c.eyes[i];
        if (eye) Object.assign(eye, { el: part, pupil, lid, drawn: "" });
        else c.eyes.push({ x: c.gaze.x * reach(c.face), y: c.gaze.y * reach(c.face), vx: 0, vy: 0, spring: between(0.75, 1.25), el: part, pupil, lid, drawn: "" });
      });
      this.draw(c, now());
    }
    this.critters = met;
    this.wake();
  };

  private born(color: string): Critter {
    const t = now();
    const blinks = between(14, 45);
    const glances = between(2, 9);
    const droops = between(25, 75);
    return {
      color, face: faces[color], x: 0, y: 0, el: this.board, eyes: [], gaze: this.elsewhere(),
      slow: Math.random() < 0.12 ? between(0.5, 1.1) : between(0.04, 0.4),
      blinks, glances, droops, sleeps: droops + between(5, 30),
      wide: between(1.18, 1.42), tiny: between(0.5, 0.75),
      look: this.sight ? t + between(0, 0.5) : Infinity, blink: t + Math.random() * blinks, glance: t + Math.random() * glances, alarm: Infinity,
      kicks: [], away: 0, shutting: -1, lid: 0, fright: 0, loose: 0,
    };
  }

  /** Anywhere. Often more or less ahead. */
  private elsewhere(): Point {
    const turn = Math.random() * 2 * Math.PI;
    const far = Math.random() < 0.4 ? between(0, 0.35) : between(0.6, 1);
    return { x: Math.cos(turn) * far, y: Math.sin(turn) * far };
  }

  private rest() {
    cancelAnimationFrame(this.frame);
    clearTimeout(this.timer);
    this.frame = this.timer = 0;
  }

  private wake() {
    if (this.frame || still.matches || !this.critters.size) return;
    this.rest();
    this.last = now();
    this.frame = requestAnimationFrame(this.tick);
  }

  private tick = () => {
    this.frame = 0;
    if (still.matches) return;
    const t = now();
    const dt = Math.min(0.034, t - this.last);
    this.last = t;
    const sight = typeof this.sight === "function" ? this.sight() : this.sight;
    let next = Infinity;
    for (const [who, c] of this.critters) next = Math.min(next, this.live(c, who, sight, t, dt));
    // Between one thing and the next, there's nothing to draw. Once all are asleep, nothing ever.
    if (next <= t + 0.02) this.frame = requestAnimationFrame(this.tick);
    else if (next < Infinity) this.timer = window.setTimeout(() => this.wake(), (next - t) * 1000);
  };

  /** Move one along, and say when it next has something to do. */
  private live(c: Critter, who: string, sight: Sight | null, t: number, dt: number): number {
    const idle = t - this.stirred;
    const drowsy = idle > c.sleeps ? 1 : idle > c.droops ? 0.56 : 0;
    // Waking takes each its own time. It starts with a blink or two.
    if (c.lid > 0.3 && !drowsy && idle < c.slow * 2) return Math.min(this.stirred + c.slow * 2, this.advance(c, t, dt, c.lid));

    if (t >= c.look) {
      c.look = typeof this.sight === "function" ? t + c.slow : Infinity;
      if (!sight) c.glance = t + between(0.2, 1.5);
      else if (t >= c.away) {
        const along = who === "shot" && sight.dx !== undefined;
        const [dx, dy] = along ? [sight.dx!, sight.dy!] : [sight.x - c.x, sight.y - c.y];
        const far = Math.hypot(dx, dy) || 1;
        const much = along ? 1 : Math.min(1, far / 1.5);
        c.gaze = { x: (dx / far) * much, y: (dy / far) * much };
      }
    }
    if (t >= c.glance && drowsy < 1) {
      c.glance = t + c.glances * between(0.5, 1.5);
      // With something to watch, only a few get distracted, and not for long.
      if (!sight) c.gaze = this.elsewhere();
      else if (Math.random() < 0.3) {
        c.gaze = this.elsewhere();
        c.away = c.look = t + between(0.4, 1.1);
      }
    }
    if (t >= c.blink) {
      if (!drowsy) c.shutting = t;
      c.blink = t + (Math.random() < 0.06 ? 0.4 : c.blinks * between(0.4, 1.6));
    }
    const next = this.advance(c, t, dt, drowsy);
    return Math.min(next, c.look, c.alarm > t ? c.alarm : Infinity, ...(drowsy < 1 ? [c.glance, drowsy ? Infinity : c.blink, this.stirred + (drowsy ? c.sleeps : c.droops)] : []));
  }

  /** The motion itself. */
  private advance(c: Critter, t: number, dt: number, lid: number): number {
    let next = Infinity;
    c.kicks = c.kicks.filter((kick) => {
      if (kick.at > t) {
        next = Math.min(next, kick.at);
        return true;
      }
      for (const eye of c.eyes) {
        eye.vx += kick.x * between(0.7, 1.3);
        eye.vy += kick.y * between(0.7, 1.3);
      }
      c.loose = 1;
      return false;
    });
    c.loose = Math.max(0, c.loose - dt / 0.9);
    const fright = t >= c.alarm ? 1 : 0;
    c.fright += (fright - c.fright) * Math.min(1, dt * 30);
    // Lids fall slowly and open fast.
    c.lid = lid > c.lid ? Math.min(lid, c.lid + dt * 0.5) : Math.max(lid, c.lid - dt * 5);

    let busy = c.loose > 0 || c.lid !== lid || Math.abs(fright - c.fright) > 0.01 || t - c.shutting < BLINK;
    const rim = reach(c.face);
    for (const eye of c.eyes) {
      const spring = (c.loose ? 170 : 480) * eye.spring;
      const drag = 34 - 29 * c.loose;
      const [x, y] = [c.gaze.x * rim, c.gaze.y * rim];
      // Two short steps, which stay steady when frames are slow.
      for (let i = 0; i < 2; i++) {
        eye.vx += ((x - eye.x) * spring - eye.vx * drag) * (dt / 2);
        eye.vy += ((y - eye.y) * spring - eye.vy * drag) * (dt / 2);
        eye.x += eye.vx * (dt / 2);
        eye.y += eye.vy * (dt / 2);
        // It rattles off the rim.
        const far = Math.hypot(eye.x, eye.y);
        if (far > rim) {
          const [nx, ny] = [eye.x / far, eye.y / far];
          const out = Math.max(0, eye.vx * nx + eye.vy * ny) * 1.5;
          Object.assign(eye, { x: nx * rim, y: ny * rim, vx: eye.vx - out * nx, vy: eye.vy - out * ny });
        }
      }
      if (Math.hypot(eye.vx, eye.vy) > 0.02 || Math.hypot(x - eye.x, y - eye.y) > 0.01) busy = true;
    }
    this.draw(c, t);
    return busy ? t : next;
  }

  private draw(c: Critter, t: number) {
    const blink = t - c.shutting < BLINK ? Math.sin((Math.PI * (t - c.shutting)) / BLINK) * 1.3 : 0;
    const { rest } = c.face;
    const closing = still.matches ? 0 : Math.min(1, Math.max(c.lid, blink));
    const shut = Math.max(rest, closing) * (1 - c.fright);
    const wide = 1 + (c.wide - 1) * c.fright;
    const tiny = 1 - (1 - c.tiny) * c.fright;
    c.eyes.forEach((eye, i) => {
      const pupil = `translate(${eye.x.toFixed(3)} ${eye.y.toFixed(3)}) scale(${tiny.toFixed(2)})`;
      const drawn = `${pupil}${shut.toFixed(2)} ${wide.toFixed(2)}`;
      if (drawn === eye.drawn) return;
      eye.drawn = drawn;
      eye.el.setAttribute("transform", `scale(${wide.toFixed(2)})`);
      eye.el.classList.toggle("shut", shut > 0.9);
      eye.pupil.setAttribute("transform", pupil);
      eye.lid.setAttribute("d", lidPath(shut));
      if (c.face.tilt) eye.lid.setAttribute("transform", slant(c.face, c.face.eyes[i].x, closing));
    });
  }
}
