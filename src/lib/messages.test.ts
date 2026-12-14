import { expect, test } from "vitest";
import { pick } from "./messages";

const list = (n: number) => Array.from({ length: n }, (_, i) => `m${i}`);

/// Proves BRK-3 AC3.
test("a list shows in a shuffled order, every message once per round, never twice in a row", () => {
  for (const seed of [0, 1, 7, 12345, 0xffffffff]) {
    for (const n of [1, 2, 3, 6, 8, 9, 13]) {
      const shown = Array.from({ length: n * 6 }, (_, turn) => pick(list(n), turn, seed));
      // each round of n breaks shows all n messages
      for (let r = 0; r < 6; r++) expect(new Set(shown.slice(r * n, (r + 1) * n)).size).toBe(n);
      // no message twice in a row, also where one round meets the next
      if (n > 1) shown.slice(1).forEach((m, i) => expect(m).not.toBe(shown[i]));
      // the same turn and seed give the same message (every display agrees)
      expect(pick(list(n), 5, seed)).toBe(shown[5]);
    }
  }
  // shuffled: not simply the list in order, and the order changes from one round to the next
  const rounds = [0, 1, 2].map((r) => Array.from({ length: 8 }, (_, i) => pick(list(8), r * 8 + i, 42)).join());
  expect(rounds[0]).not.toBe(list(8).join());
  expect(new Set(rounds).size).toBe(3);
  expect(pick([], 0, 0)).toBe("");
});
