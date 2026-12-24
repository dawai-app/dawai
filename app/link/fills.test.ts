// The sums for stutter fills: what two curves come to, and what a new or changed fill does to those beside it.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fillAt, put } from "../views/fills.ts";
import { fillsOf, type At } from "./fills.ts";

const points = <T,>(...all: [number, T][]): At<T>[] => all.map(([at, value]) => ({ at, value }));
const off = { hold: false, slice: 0.25 }, said = (slice: number) => `${slice} beats`;

test("two slices while it's held are two fills, and a gap of one tick is a fresh grab, not a gap", () => {
  const hold = points([0, false], [4, true], [6, false], [8, true], [9 - 1 / 960, false], [9, true], [10, false]);
  assert.deepEqual(fillsOf(hold, points([0, 0.25], [5, 0.125], [8, 0.33]), off, 100, said), [
    { from: 4, beats: 1, rate: 2 },
    { from: 5, beats: 1, rate: 3 },
    { from: 8, beats: 1 - 1 / 960, rate: 2, says: "0.33 beats" },
    { from: 9, beats: 1, rate: 2, says: "0.33 beats", fresh: true },
  ]);
  assert.deepEqual(fillsOf([], [], off, 100, said), []);
  assert.deepEqual(fillsOf(points([4, true]), [], off, 8, said), [{ from: 0, beats: 8, rate: 2 }], "before its first point a curve says the same");
});

test("a fill takes the place of what's under it, and its ends are where a press takes hold of them", () => {
  const all = [{ from: 4, beats: 4, rate: 2 as const }];
  assert.deepEqual(put(all, { from: 5, beats: 1, rate: 3 }), [{ from: 4, beats: 1, rate: 2 }, { from: 5, beats: 1, rate: 3 }, { from: 6, beats: 2, rate: 2, fresh: false }]);
  assert.deepEqual(put(all, { from: 12, beats: 4, rate: 2 }, all[0]), [{ from: 12, beats: 4, rate: 2 }]);
  assert.deepEqual([4.05, 6, 7.95].map((beat) => fillAt(all, beat, 2, 40)?.hold), ["start", "move", "end"]);
  assert.equal(fillAt(all, 6, 1, 40), undefined);
});
