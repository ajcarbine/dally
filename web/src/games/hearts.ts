// What's particular to Hearts. The table is in tricks.ts.
import { short, strength, suitOf } from "../cards";
import { suits } from "../icons";
import { best, mountTricks, NAMES, type Rules, signed, table } from "./tricks";

const QUEEN_OF_SPADES = 11, HEARTS = 1;
const cost = (c: number) => (c === QUEEN_OF_SPADES ? 13 : Number(suitOf(c) === HEARTS));

const rules: Rules = {
  id: "hearts",
  name: "Hearts",
  spades: false,
  ends: [100, 50],

  status(game, seat) {
    const points = game.points()[seat];
    return { html: `${suits[HEARTS]}<b>${points}</b>`, label: `${points} ${points === 1 ? "point" : "points"} this hand` };
  },

  scores(game) {
    const scores = [...game.scores()];
    return [{
      html: `<span>Score</span><div class="tr-scores">${scores.map((n, s) => `<span>${NAMES[s]}</span><b>${n}</b>`).join("")}</div>`,
      label: `Score: ${scores.map((n, s) => `${NAMES[s]} ${n}`).join(", ")}`,
    }];
  },

  result(game) {
    const change = game.change(), scores = game.scores(), won = game.winners();
    return table(["This hand", "Score"], NAMES.map((name, s) => ({ name, cells: [signed(change[s]), `${scores[s]}`], won: won.includes(s) })));
  },

  message(game) {
    const won = game.winners();
    if (won.length) {
      const others = [...won].filter((s) => s).map((s) => NAMES[s]).join(" and ");
      if (won[0]) return won.length > 1 ? `${others} tied.` : `${others} won.`;
      return won.length > 1 ? `You tied with ${others}!` : "You won!";
    }
    const moon = game.points().indexOf(26);
    return moon < 0 ? "" : moon ? `${NAMES[moon]} shot the moon.` : "You shot the moon!";
  },

  why(card, trick) {
    const it = `the ${short(card)}`;
    if (!trick.length) return strength(card) < 7 ? `Lead ${it}. It's low, so someone may go over it.` : `Lead ${it}.`;
    if (suitOf(card) !== suitOf(trick[0])) return `Get rid of ${it}.`;
    const top = best(trick, false);
    if (strength(card) < strength(top)) return `Play ${it}. It's under the ${short(top)}.`;
    if (trick.length < 3) return `Play ${it}. Someone may still go over it.`;
    return `Take the trick with ${it}.${trick.some(cost) ? "" : " There are no points in it."}`;
  },
};

export const mountHearts = (root: HTMLElement) => mountTricks(root, rules);
