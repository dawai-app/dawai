// The corners of a line of automation, as the lanes draw it.
import assert from "node:assert/strict";
import { test } from "node:test";
import { corners, places, repeated, said, valueAt } from "../views/automation.ts";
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
