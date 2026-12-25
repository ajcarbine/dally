// A small drawing of how each kind of Solitaire is dealt, for picking one.

const W = 48; // the drawing's width and height
const CARD = { w: 7.4, h: 10.4 };

const card = (x: number, y: number, cls = "") =>
  `<rect class="${cls}" x="${x.toFixed(2)}" y="${y.toFixed(2)}" width="${CARD.w}" height="${CARD.h}" rx="1.3"/>`;

const range = (n: number) => Array.from({ length: n }, (_, i) => i);

/** Where the `i`th of `n` cards in a row goes, with `pitch` from one to the next. */
const across = (i: number, n: number, pitch: number) => (W - CARD.w - (n - 1) * pitch) / 2 + i * pitch;

/** Columns side by side, each with some cards face down and the rest face up. */
const columns = (y: number, list: { down: number; up: number }[]) =>
  list.flatMap(({ down, up }, c) =>
    range(down + up).map((i) => card(across(c, list.length, 8.8), y + Math.min(i, down) * 2.4 + Math.max(0, i - down) * 4.6, i < down ? "down" : "")),
  );

const row = (y: number, n: number, pitch: number, cls = "") => range(n).map((i) => card(across(i, n, pitch), y, cls));

const draw = (cards: string[]) => `<svg class="so-picture" viewBox="0 0 ${W} ${W}" aria-hidden="true">${cards.join("")}</svg>`;

export const pictures = {
  klondike: draw(columns(13, range(5).map((down) => ({ down, up: 1 })))),
  freecell: draw([...row(4, 5, 8.8, "empty"), ...columns(18, range(5).map((c) => ({ down: 0, up: c < 3 ? 4 : 3 })))]),
  yukon: draw(columns(7, range(5).map((c) => ({ down: c, up: c ? 4 : 1 })))),
  golf: draw([...columns(4, range(5).map(() => ({ down: 0, up: 4 }))), card(across(0, 1, 0), 33.5)]),
  tripeaks: draw([
    ...[1, 3, 5].map((i) => card(across(i, 7, 6.4), 11)),
    ...range(6).map((i) => card(across(i, 6, 6.4), 18.5)),
    ...row(26, 7, 6.4),
  ]),
  spider: draw([
    ...columns(5, [3, 3, 2, 2, 2].map((down) => ({ down, up: 2 }))),
    ...range(3).map((i) => card(across(i, 3, 5), 33.5, "down")),
  ]),
  pyramid: draw(range(5).flatMap((r) => row(6.5 + r * 6, r + 1, 8.6))),
};
