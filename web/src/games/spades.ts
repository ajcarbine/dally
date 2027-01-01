// What's particular to Spades. The table is in tricks.ts.
import { short, strength, suitOf } from "../cards";
import type { Tricks } from "../wasm";
import { best, mountTricks, NAMES, number, type Rules, signed, table } from "./tricks";

const SPADES = 0;
const SIDES = [`${NAMES[0]} and ${NAMES[2]}`, `${NAMES[1]} and ${NAMES[3]}`];
const bidName = (n: number) => (n ? String(n) : "nil");

/** What a side bid, and the tricks that count toward it. A nil bidder's don't. */
function contract(game: Tricks, side: number) {
  const bids = game.bids(), tricks = game.tricks();
  const seats = [side, side + 2].filter((s) => bids[s] > 0);
  return [bids, tricks].map((of) => seats.reduce((sum, s) => sum + of[s], 0));
}

const rules: Rules = {
  id: "spades",
  name: "Spades",
  spades: true,
  ends: [500, 250],

  status(game, seat) {
    const bid = game.bids()[seat], took = game.tricks()[seat];
    if (bid < 0) return { html: "", label: "no bid yet" };
    if (game.phase === 1) return { html: `<span>Bid</span><b>${bidName(bid)}</b>`, label: `bid ${bidName(bid)}` };
    return { html: `<b>${took}</b><span>of ${bidName(bid)}</span>`, label: `bid ${bidName(bid)}, took ${took} this hand` };
  },

  scores(game) {
    const scores = game.scores(), bags = game.bags();
    return SIDES.map((name, s) => {
      const extra = bags[s] ? `${bags[s]} extra` : "";
      return {
        html: `<span class="side">${name}</span><span>Score <b>${number(scores[s])}</b></span>${extra && `<small>${extra}</small>`}`,
        label: `${name}, score ${scores[s]}${extra && `, ${extra}`}`,
      };
    });
  },

  result(game) {
    const change = game.change(), scores = game.scores(), won = game.winners();
    return table(
      ["Bid", "Took", "This hand", "Score"],
      SIDES.map((name, s) => {
        const [bid, took] = contract(game, s);
        return { name, cells: [`${bid}`, `${took}`, signed(change[s]), number(scores[s])], won: won.includes(s) };
      }),
    );
  },

  message(game) {
    const won = game.winners();
    if (won.length) return won[0] ? `${SIDES[1]} won.` : `${SIDES[0]} won!`;
    // A nil is worth as much as a whole hand, so say how it went.
    const bids = game.bids(), tricks = game.tricks();
    return NAMES.flatMap((name, s) => (bids[s] ? [] : [`${name} ${tricks[s] ? "missed" : "made"} nil.`])).join(" ");
  },

  why(card, trick, winning) {
    const it = `the ${short(card)}`;
    if (!trick.length) return card % 13 ? `Lead ${it}.` : `Lead ${it}. It's the highest of its suit.`;
    const top = best(trick, true);
    const follows = suitOf(card) === suitOf(trick[0]);
    const takes = suitOf(card) === suitOf(top) ? strength(card) > strength(top) : suitOf(card) === SPADES;
    if (takes) return follows ? `Go over the ${short(top)} with ${it}.` : `Trump it with ${it}.`;
    if (!follows) return `Get rid of ${it}.`;
    return winning === 2 ? `Play ${it}. ${NAMES[2]} is winning the trick.` : `Play ${it}, and let ${NAMES[winning]} have the trick.`;
  },
};

export const mountSpades = (root: HTMLElement) => mountTricks(root, rules);
