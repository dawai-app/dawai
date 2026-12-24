// The step grid's sums.
import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap } from "../time/map.ts";
import { barsIn } from "../views/bars.ts";
import { boxes } from "../views/rows.ts";
import { boxUnder, hitsOf, nearestBox, newHit } from "../views/steps.ts";

const song = (top: number, bottom: number) => ({ time: new TimeMap([{ at: 0, top, bottom }], [{ at: 0, bpm: 120, glides: false }]) });
const hit = (id: string, at: number) => ({ id, at, long: 0.25, pitch: 36, loud: 1 });
const ids = (all: readonly { id?: string }[]) => all.map((n) => n.id);
/** A clip of one bar from the start of the song, with the boxes of two of its repeats. */
const bar = (top: number, bottom: number, step: number) => {
  const every = (top * 4) / bottom, loop = { from: 0, into: 0, every }, cells = boxes(barsIn(song(top, bottom), [0, 2 * every]), step, 0, 2 * every, 100);
  const of = (at: number, notes: ReturnType<typeof hit>[]) => ids(hitsOf(notes, boxUnder(cells, at + 0.01)!, cells, loop, 2 * every, [0, 2 * every]));
  return { loop, cells, of };
};

test("a hit belongs to the box whose start is nearest, the earlier one if it's halfway, also when it's swung", () => {
  const { of, cells } = bar(4, 4, 0.5);
  const notes = [hit("on", 1), hit("swung", 0.7), hit("half", 1.25), hit("late", 1.3)]; // swung to 70 % of a quarter: still the second eighth
  assert.deepEqual([of(0.5, notes), of(1, notes), of(1.5, notes)], [["swung"], ["on", "half"], ["late"]]);
  assert.equal(nearestBox(cells, 0.25)!.at, 0);
});

test("a bar of 7/8 has its last box cut, and triplets have boxes of a sixth of a beat", () => {
  const seven = bar(7, 8, 1);
  assert.deepEqual(seven.cells.slice(0, 5).map((c) => [c.at, c.long]), [[0, 1], [1, 1], [2, 1], [3, 0.5], [3.5, 1]]);
  assert.deepEqual(seven.of(3, [hit("a", 3.1)]), ["a"]);
  const three = bar(4, 4, 1 / 6);
  assert.deepEqual(three.of(1 / 3, [hit("a", 1 / 3), hit("b", 0.5)]), ["a"]);
});

test("a hit at the loop's end belongs to the next repeat's first box, only while that's on screen", () => {
  const { loop, cells, of } = bar(4, 4, 0.5), notes = [hit("end", 3.9)];
  assert.deepEqual([of(4, notes), of(3.5, notes)], [["end"], []]);
  assert.deepEqual(of(0, notes), []); // the repeat before the first isn't in the clip
  assert.deepEqual(ids(hitsOf(notes, boxUnder(cells, 4.01)!, cells, loop, 8, [4, 8])), []); // nor is one that's scrolled away
});

test("a new hit is at the box's start as a place in the loop, a sixteenth long at most, in a clip that starts partway", () => {
  const loop = { from: 8, into: 3, every: 4 };
  assert.deepEqual(newHit({ at: 9.5, long: 0.5 }, loop, 36, 1), { at: 0.5, long: 0.25, pitch: 36, loud: 1 });
  assert.equal(newHit({ at: 8, long: 0.125 }, loop, 36, 1).long, 0.125);
});
