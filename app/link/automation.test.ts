// The corners of a line of automation, as the lanes draw it.
import assert from "node:assert/strict";
import { test } from "node:test";
import { corners, inLoop, partner, places, repeated, room, said, onto, stroked, under, valueAt, yOf } from "../views/automation.ts";
import type { Point } from "../views/model.ts";

const point = (at: number, value: number, then: "line" | "hold" = "line"): Point => ({ id: `p${at} ${value}`, at, value, then, text: `${value}` });
const flat = (all: { at: number; value: number }[]) => all.map((c) => [c.at, c.value]);

test("straight between two points, level before the first and after the last, and a step where one holds", () => {
  const line = [point(4, 0.2, "hold"), point(8, 0.8), point(12, 0.4)];
  assert.deepEqual(flat(corners(line, [0, 16])), [[0, 0.2], [4, 0.2], [8, 0.2], [8, 0.8], [12, 0.4], [16, 0.4]]);
  assert.equal(valueAt(line, 10), 0.6000000000000001);
  assert.deepEqual(flat(corners(line, [9, 11])), [[9, 0.7000000000000001], [11, 0.5]], "only what's in sight");
  assert.deepEqual(flat(corners([point(0, 0), point(4, 1), point(4.001, 0.5)], [0, 8])), [[0, 0], [4, 1], [4.001, 0.5], [8, 0.5]], "a jump");
  assert.deepEqual(flat(corners([point(0, 0), point(4, 1)], [0, 8], true)), [[0, 0], [4, 0], [4, 1], [8, 1]], "a switch only steps");
});

test("a clip's line starts again at each repeat, and is cut off where the loop ends", () => {
  const line = [point(0, 0), point(8, 1)]; // the loop is 4 beats, so it only gets halfway
  assert.deepEqual(flat(repeated(line, { from: 16, until: 24, into: 0, every: 4 }, [0, 32])), [[16, 0], [20, 0.5], [20, 0], [24, 0.5]]);
  // One that starts two beats into its loop, and ends partway.
  assert.deepEqual(flat(repeated(line, { from: 16, until: 21, into: 2, every: 4 }, [0, 32])), [[16, 0.25], [18, 0.5], [18, 0], [21, 0.375]]);
  assert.deepEqual(flat(repeated(line, { from: 16, until: 24, into: 0, every: 4 }, [22, 23])), [[22, 0.25], [23, 0.375]]);
  assert.deepEqual(flat(places([point(0, 0), point(3, 1), point(6, 1)], [0, 32], { from: 16, until: 23, into: 2, every: 4 })), [[17, 1], [18, 0], [21, 1], [22, 0]], "none from past the loop's end");
});

test("what a screen reader says of a lane", () => {
  assert.equal(said("Level", [point(0, 1), point(4, 2)]), "Level automation, 2 points, from 1 to 2");
  assert.equal(said("Level", undefined), "Level automation, no line");
});

test("the point under the pointer in a clip's third repeat, and a jump's upright", () => {
  const line = [point(1, 0.5), point(2, 0.2), point(2 + 1 / 960, 0.8)], clip = { from: 16, until: 32, into: 0, every: 4 };
  const x = (beat: number) => beat * 10, at = (beat: number, value: number) => ({ x: x(beat), y: yOf(value, 100) });
  const hit = under(line, at(25, 0.5), x, 100, 25, clip)!;
  assert.deepEqual([hit.id, hit.origin, hit.upright], [line[0]!.id, 24, false]);
  assert.equal(inLoop(25, clip), 1);
  const up = under(line, at(26, 0.5), x, 100, 26, clip)!;
  assert.deepEqual([up.id, up.upright], [line[1]!.id, true]);
  assert.equal(under(line, at(34, 0.5), x, 100, 34, clip), undefined, "none past the clip's end");
  assert.deepEqual([partner(line, line[1]!.id)?.id, partner(line, line[2]!.id)?.id, partner(line, line[0]!.id)], [line[2]!.id, line[1]!.id, undefined]);
});

test("sideways a point stops at the neighbours that stay, at the start and at the loop's end", () => {
  const line = [point(1, 0), point(4, 1), point(6, 0)];
  assert.deepEqual(room(line, new Set([line[1]!.id])), [-3, 2], "one by itself can land on a neighbour");
  assert.deepEqual(room(line, new Set([line[0]!.id, line[1]!.id])), [-1, 2 - 1 / 960], "several stop a tick short");
  assert.deepEqual(room(line, new Set([line[2]!.id]), 8), [-2, 2 - 1 / 960]);
});

test("a stroke has one value at each moment, and going back over it takes the new one", () => {
  let line = stroked(new Map(), undefined, { at: 1, value: 0.1 });
  for (const [from, at, value] of [[1, 2, 0.2], [2, 3, 0.3], [3, 4, 0.4], [4, 2.5, 0.9]] as const) line = stroked(line, from, { at, value });
  assert.deepEqual([...line].sort(([a], [b]) => a - b), [[1, 0.1], [2, 0.2], [2.5, 0.9], [4, 0.4]]);
});

test("a point put where another is, at another height, lands on it", () => {
  const all = [{ id: "a", at: 4, value: 0.2, text: "", then: "line" as const }, { id: "b", at: 8, value: 0.6, text: "", then: "line" as const }];
  assert.deepEqual([onto(all, 8, 0.2, "a"), onto(all, 8, 0.6, "a"), onto(all, 6, 0.2, "a"), onto(all, 4, 0.9, "a")], [true, false, false, false]);
});
