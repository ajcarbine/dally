// Plays the sounds in sounds.ts, in the theme's version if it has one. A game plays a sound where
// a move is made, not where the board is drawn. A mistake only sounds different if the board
// marks it. Otherwise it would give away what Check is for.
//
// Sound is off until it's turned on, and the choice is kept on the device.
import { between, SOUNDS, THEMED, type Noise, type Part, type Recording, type Sound } from "./sounds";
import { appearance, type ThemeName } from "./theme";
import { store } from "./ui";

export type { Sound };

const KEY = "dally.sound";
/** The same sound again sooner than this is left out, so many at once make one. */
const APART_MS = 45;
/** How far the pitch strays each time, so repeated taps don't grate. */
const STRAY = 0.035;
/** A sound that would start later than this is dropped instead. */
const LATE_MS = 250;
const VOLUME = 0.5;
/**
 * How far ahead a sound is set to start, in seconds. One set for right now is already late by the
 * time it plays, so it starts partway up, with a click.
 */
const AHEAD = 0.015;

const FILTERS: Record<Noise, BiquadFilterType> = { noise: "bandpass", rumble: "lowpass", hiss: "highpass" };

/* ---------- Making them ---------- */
const buffers = new WeakMap<BaseAudioContext, AudioBuffer>();

/**
 * Flattens the peaks of whatever's pushed into it. The curve covers a drive of 4 at full
 * volume, and anything past that is flat already.
 */
const SQUARED = Float32Array.from({ length: 1025 }, (_, i) => Math.tanh((i / 512 - 1) * 4));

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

/** Swells and dips at random, by up to `depth`, the way a blast churns. */
function roiling(ctx: BaseAudioContext, depth: number, start: number, length: number) {
  const churn = ctx.createGain();
  const turns = Float32Array.from({ length: Math.max(3, Math.ceil(length * 22)) }, () => 1 - depth * Math.random());
  turns[0] = 1; // the first moment is the loudest
  churn.gain.setValueCurveAtTime(turns, start, length);
  return churn;
}

/** Add a sound to what `ctx` plays, starting now. */
export function perform(ctx: BaseAudioContext, sound: Sound, pitch = 1, theme: ThemeName = appearance().theme) {
  const made: Part[] | (() => Part[]) = THEMED[theme]?.[sound] ?? SOUNDS[sound];
  performParts(ctx, typeof made === "function" ? made() : made, pitch);
}

export function performParts(ctx: BaseAudioContext, parts: Part[], pitch: number) {
  const volume = ctx.createGain();
  volume.gain.value = VOLUME;
  volume.connect(ctx.destination);
  const now = ctx.currentTime + AHEAD;
  for (const part of parts) {
    const start = now + (part.at ?? 0);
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
    const { wave, from, to = from, length, loud, rise = 0.003, drive, roil } = part;
    const end = start + length;
    const slide = (pitched: AudioParam) => {
      pitched.setValueAtTime(from * pitch, start);
      pitched.exponentialRampToValueAtTime(to * pitch, end);
    };
    const shape = ctx.createGain();
    shape.gain.setValueAtTime(0, start);
    shape.gain.linearRampToValueAtTime(loud, start + rise);
    shape.gain.exponentialRampToValueAtTime(0.001, end);
    if (roil) shape.connect(roiling(ctx, roil, start, length)).connect(volume);
    else shape.connect(volume);
    let into: AudioNode = shape;
    if (drive) {
      into = ctx.createGain();
      (into as GainNode).gain.value = drive / 4;
      const squared = ctx.createWaveShaper();
      squared.curve = SQUARED;
      into.connect(squared).connect(shape);
    }

    let source: AudioScheduledSourceNode;
    if (wave in FILTERS) {
      const noise = ctx.createBufferSource();
      noise.buffer = whiteNoise(ctx);
      noise.loop = true; // for one that starts near the end
      const filter = ctx.createBiquadFilter();
      filter.type = FILTERS[wave as Noise];
      slide(filter.frequency);
      noise.connect(filter).connect(into);
      noise.start(start, between(0, 2));
      source = noise;
    } else {
      const tone = ctx.createOscillator();
      tone.type = wave as OscillatorType;
      slide(tone.frequency);
      tone.connect(into);
      tone.start(start);
      source = tone;
    }
    source.stop(end);
  }
}

/* ---------- Playing them ---------- */
let on = saved();
let ctx: AudioContext | null = null;
const played = new Map<string, number>();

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
  const strayed = pitch * between(1 - STRAY, 1 + STRAY);
  start(sound, (ctx) => perform(ctx, sound, strayed));
}

/** For a sound that's the same in every theme. Its pitch doesn't stray, so it can be in tune with others. */
export function playParts(name: string, make: () => Part[]) {
  start(name, (ctx) => performParts(ctx, make(), 1));
}

function start(name: string, perform: (ctx: BaseAudioContext) => void) {
  if (!on || document.hidden) return;
  const now = performance.now();
  if (now - (played.get(name) ?? -Infinity) < APART_MS) return;
  played.set(name, now);
  const waking = wake();
  if (!waking) return perform(ctx!);
  waking.then(() => {
    if (ctx?.state === "running" && performance.now() - now < LATE_MS) perform(ctx);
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
