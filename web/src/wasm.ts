import init from "./wasm/pkg/dally_wasm.js";

export { Bridges, Corral, Galaxies, LightUp, Loopy, Mahjong, Mancala, Minesweeper, Pinball, Rubble, Shimmy, Signpost, Solitaire, Sudoku, Tricks, Tumble, Unequal, Unruly, Whittle, Windfall, type WindfallShot } from "./wasm/pkg/dally_wasm.js";

let ready: Promise<unknown> | null = null;

/** Load the game cores once; every game screen awaits this. */
export function initWasm() {
  ready ??= init();
  return ready;
}

/** A fresh 64-bit seed as two u32 halves. */
export function randomSeed(): [number, number] {
  const a = new Uint32Array(2);
  crypto.getRandomValues(a);
  return [a[0], a[1]];
}
