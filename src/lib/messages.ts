import type { BreakView } from "./intent";
import { type ListKey, tl } from "./i18n";

/** Built-in break messages (specs/product/break-screen.md), in the language in use (APP-11). Editable in Settings →
 *  Break screen and per break type; a list you edited shows as you wrote it. */
export const MESSAGES = {
  short: () => tl("builtin.messages.short"),
  long: () => tl("builtin.messages.long"),
};

/** Your break types' built-in messages, by type id. Other types and custom breaks use the long-break list. */
const TYPE_MESSAGES: Record<string, ListKey> = {
  lunch: "builtin.messages.lunch",
  walk: "builtin.messages.walk",
  coffee: "builtin.messages.coffee",
  "stepping-out": "builtin.messages.stepping-out",
};

/** The built-in list for a break type (by id). */
export const builtIn = (id: string | null | undefined) => (id && TYPE_MESSAGES[id] ? tl(TYPE_MESSAGES[id]) : MESSAGES.long());

/** The messages a break screen picks from: your own list, else the built-in one for the break. */
export function messagesFor(v: BreakView, settings: Record<string, any> | null): string[] {
  if (v.own) return v.messages?.length ? v.messages : builtIn(v.own.id);
  const custom: string[] | undefined = settings?.[v.kind === "short" ? "messagesShort" : "messagesLong"];
  return custom?.length ? custom : MESSAGES[v.kind === "short" ? "short" : "long"]();
}

/** BRK-3: the message for a list's `turn`-th break (counted per list by the stage). The list shows in a shuffled
 *  order, a new one each round, with no repeats until every message has shown, and a round never starts with the
 *  message the last one ended on. `seed` (per launch) picks the orders, so every display shows the same. */
export function pick(list: string[], turn: number, seed: number): string {
  const n = list.length;
  if (n <= 2) return list[(turn + seed) % n] ?? "";
  const round = Math.floor(turn / n);
  const order = shuffled(n, seed, round);
  if (round > 0 && order[0] === shuffled(n, seed, round - 1)[n - 1]) [order[0], order[1]] = [order[1], order[0]];
  return list[order[turn % n]];
}

/** 0 … n−1 in an order fixed by `seed` and `round` (Fisher–Yates on a small seeded generator). With n ≥ 3, swapping
 *  the first two never moves the last, so the round before's last needs no look further back. */
function shuffled(n: number, seed: number, round: number): number[] {
  let s = (seed ^ Math.imul(round + 1, 0x9e3779b9)) >>> 0;
  const next = () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let x = Math.imul(s ^ (s >>> 15), s | 1);
    x ^= x + Math.imul(x ^ (x >>> 7), x | 61);
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
  const order = Array.from({ length: n }, (_, i) => i);
  for (let i = n - 1; i > 0; i--) {
    const j = Math.floor(next() * (i + 1));
    [order[i], order[j]] = [order[j], order[i]];
  }
  return order;
}
