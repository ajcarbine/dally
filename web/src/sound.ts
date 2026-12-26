// Sounds for the things you do, which all the games share. They're made in code, so there's
// nothing to download or license, apart from cards, which are recordings (see card-sounds/). A game plays a sound where a move is made, not where the board is
// drawn. A mistake only sounds different if the board marks it. Otherwise it would give away what
// Check is for.
//
// Sound is off until it's turned on, and the choice is kept on the device.
import { store } from "./ui";

const KEY = "dally.sound";
/** The same sound again sooner than this is left out, so many at once make one. */
const APART_MS = 45;
/** How far the pitch strays each time, so repeated taps don't grate. */
const STRAY = 0.035;
/** A sound that would start later than this is dropped instead. */
const LATE_MS = 250;
const VOLUME = 0.5;

const FILTERS = { noise: "bandpass", rumble: "lowpass", hiss: "highpass" } as const;

/** One part of a sound. Times are in seconds, and pitches in hertz. */
interface Tone {
  /** A steady wave, or noise with only what's around `from` let through, below it, or above it. */
  wave: OscillatorType | keyof typeof FILTERS;
  from: number;
  /** Where the pitch slides to by the end. */
  to?: number;
  length: number;
  loud: number;
  at?: number;
  /** How long it takes to reach full volume. */
  rise?: number;
}
/** Any one of the recordings of this kind. */
interface Recording {
  recording: "place" | "slide";
  loud: number;
  at?: number;
}
type Part = Tone | Recording;

const notes = (pitches: number[], apart: number, length: number, loud: number): Part[] =>
  pitches.map((from, i) => ({ wave: "sine", from, length, loud, at: i * apart }));

const between = (least: number, most: number) => least + Math.random() * (most - least);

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

/** Two hard tiles touching. */
function clack(at = 0, loud = 1): Tone[] {
  const bright = between(0.9, 1.12);
  return [
    { wave: "noise", from: 2500 * bright, length: 0.022, loud: 1.4 * loud, at, rise: 0.001 },
    { wave: "sine", from: 1240 * bright, to: 1130 * bright, length: 0.06, loud: 0.36 * loud, at, rise: 0.001 },
    { wave: "rumble", from: 600, to: 300, length: 0.035, loud, at, rise: 0.001 },
  ];
}

/** Tiles being mixed. */
const clatter = () => Array.from({ length: 16 }, (_, i) => clack(i * 0.045 + between(0, 0.04), between(0.25, 0.7))).flat();

/** Bubbles going one after another, each a little higher. */
const pops = (count: number) => (): Tone[] =>
  Array.from({ length: count }, (_, i) => {
    const from = 380 * 1.09 ** i * between(0.95, 1.05);
    return { wave: "sine", from, to: from * 2.1, length: 0.06, loud: 0.4, at: i * 0.028 };
  });

const SOUNDS = {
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
  mine: [
    // A crack, the blast, and a rumble that dies away.
    { wave: "hiss", from: 1500, length: 0.05, loud: 0.5, rise: 0.001 },
    { wave: "rumble", from: 2600, to: 110, length: 0.6, loud: 0.9, rise: 0.004 },
    { wave: "rumble", from: 420, to: 70, length: 1.3, loud: 0.9, rise: 0.08 },
    { wave: "sine", from: 150, to: 32, length: 0.55, loud: 0.7 },
    // Two notes falling together, out of tune.
    { wave: "sawtooth", from: 196, to: 49, length: 0.7, loud: 0.09, at: 0.03 },
    { wave: "sawtooth", from: 208, to: 46, length: 0.7, loud: 0.09, at: 0.03 },
  ],

  /* Cards */
  card: [{ recording: "place", loud: 1 }],
  deal: dealt,

  /* Tiles */
  tile: () => clack(0, 0.6),
  match: () => [...clack(), ...clack(0.07, 0.8)],
  tiles: clatter,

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
  burst: [
    { wave: "noise", from: 700, to: 160, length: 0.3, loud: 0.9 },
    { wave: "sine", from: 170, to: 60, length: 0.26, loud: 0.6 },
  ],
  catch: notes([587.33, 880], 0.07, 0.16, 0.28),
  lost: [{ wave: "triangle", from: 330, to: 130, length: 0.34, loud: 0.4 }],
} satisfies Record<string, Part[] | (() => Part[])>;

export type Sound = keyof typeof SOUNDS;
export const ALL = Object.keys(SOUNDS) as Sound[];

/* ---------- Making them ---------- */
const buffers = new WeakMap<BaseAudioContext, AudioBuffer>();

/** Two seconds of noise. Every noisy part plays some of it, from anywhere in it. */
function whiteNoise(ctx: BaseAudioContext) {
  let buffer = buffers.get(ctx);
  if (!buffer) {
    buffer = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
    buffers.set(ctx, buffer);
  }
  return buffer;
}

const files = import.meta.glob<string>("./card-sounds/*.wav", { eager: true, query: "?url", import: "default" });
const recordings: Record<Recording["recording"], AudioBuffer[]> = { place: [], slide: [] };
let loading: Promise<unknown> | undefined;

/** Get the recordings ready. Until then, or if they can't be had, they're silent. */
export function load() {
  // Nothing is played on this, so it doesn't need a tap first.
  const decoder = new OfflineAudioContext(1, 1, 44100);
  return (loading ??= Promise.all(
    Object.entries(files).map(async ([path, url]) => {
      const kind = path.includes("place") ? "place" : "slide";
      recordings[kind].push(await decoder.decodeAudioData(await (await fetch(url)).arrayBuffer()));
    }),
  ).catch(() => (loading = undefined)));
}

/** A recording of this kind, but not the one played last. */
function another(kind: Recording["recording"]) {
  const [last, ...rest] = recordings[kind];
  if (!rest.length) return last ?? null;
  const next = rest.splice(Math.floor(Math.random() * rest.length), 1)[0];
  recordings[kind] = [next, ...rest, last];
  return next;
}

/** Add a sound to what `ctx` plays, starting now. */
export function perform(ctx: BaseAudioContext, sound: Sound, pitch = 1) {
  const volume = ctx.createGain();
  volume.gain.value = VOLUME;
  volume.connect(ctx.destination);
  const made: Part[] | (() => Part[]) = SOUNDS[sound];
  for (const part of typeof made === "function" ? made() : made) {
    const start = ctx.currentTime + (part.at ?? 0);
    if ("recording" in part) {
      const card = ctx.createBufferSource();
      card.buffer = another(part.recording);
      card.playbackRate.value = pitch * between(0.94, 1.06);
      const loud = ctx.createGain();
      loud.gain.value = part.loud;
      card.connect(loud).connect(volume);
      card.start(start);
      continue;
    }
    const { wave, from, to = from, length, loud, rise = 0.003 } = part;
    const end = start + length;
    const slide = (pitched: AudioParam) => {
      pitched.setValueAtTime(from * pitch, start);
      pitched.exponentialRampToValueAtTime(to * pitch, end);
    };
    const shape = ctx.createGain();
    shape.gain.setValueAtTime(0, start);
    shape.gain.linearRampToValueAtTime(loud, start + rise);
    shape.gain.exponentialRampToValueAtTime(0.001, end);
    shape.connect(volume);

    let source: AudioScheduledSourceNode;
    if (wave in FILTERS) {
      const noise = ctx.createBufferSource();
      noise.buffer = whiteNoise(ctx);
      noise.loop = true; // for one that starts near the end
      const filter = ctx.createBiquadFilter();
      filter.type = FILTERS[wave as keyof typeof FILTERS];
      slide(filter.frequency);
      noise.connect(filter).connect(shape);
      noise.start(start, between(0, 2));
      source = noise;
    } else {
      const tone = ctx.createOscillator();
      tone.type = wave as OscillatorType;
      slide(tone.frequency);
      tone.connect(shape);
      tone.start(start);
      source = tone;
    }
    source.stop(end);
  }
}

/* ---------- Playing them ---------- */
let on = saved();
let ctx: AudioContext | null = null;
const played = new Map<Sound, number>();

function saved() {
  try {
    return localStorage.getItem(KEY) === "on";
  } catch {
    return false;
  }
}

/** Browsers only let sound start from a tap, click, or key, so this runs on each until it has. */
function wake() {
  if (!on || document.hidden) return;
  ctx ??= new AudioContext({ latencyHint: "interactive" });
  if (ctx.state !== "running") return ctx.resume().catch(() => {});
}

function sleep() {
  // A new one is made when it's next needed. An old one can come back silent on an iPhone.
  ctx?.close().catch(() => {});
  ctx = null;
}

/** `pitch` multiplies the usual one, for sounds that depend on where something happened. */
export function play(sound: Sound, pitch = 1) {
  if (!on || document.hidden) return;
  const now = performance.now();
  if (now - (played.get(sound) ?? -Infinity) < APART_MS) return;
  played.set(sound, now);
  const strayed = pitch * between(1 - STRAY, 1 + STRAY);
  const waking = wake();
  if (!waking) return perform(ctx!, sound, strayed);
  waking.then(() => {
    if (ctx?.state === "running" && performance.now() - now < LATE_MS) perform(ctx, sound, strayed);
  });
}

/**
 * For a board that marks what breaks a rule: plays the sound of a move, or "wrong" if there's
 * now something marked that wasn't. `conflicts` lists what is, as numbers, and `marking` is
 * whether the option is on. Call it with nothing for a new board.
 */
export function moveSounds(conflicts: () => Iterable<number>, marking: () => boolean) {
  let before = new Set<number>();
  return (sound?: Sound) => {
    const now = new Set(conflicts());
    const worse = [...now].some((c) => !before.has(c));
    before = now;
    if (sound) play(worse && marking() && sound !== "undo" ? "wrong" : sound);
  };
}

export const soundOn = () => on;

export function setSound(next: boolean) {
  on = next;
  store(KEY, on ? "on" : "off");
  if (!on) return sleep();
  load();
  play("place");
}

export function initSound() {
  if (on) load();
  // Leaves music or a podcast playing, and goes quiet with an iPhone's silent switch.
  const session = (navigator as { audioSession?: { type: string } }).audioSession;
  if (session) session.type = "ambient";
  // Before the games hear of it, so the first sound isn't late.
  for (const event of ["pointerup", "keydown"]) window.addEventListener(event, () => void wake(), true);
  document.addEventListener("visibilitychange", () => document.hidden && sleep());
}
