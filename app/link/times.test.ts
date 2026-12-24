// The tempo at a place, and which bar a change from there on goes to.
import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap } from "../time/map.ts";
import { changeBar, holds, tempoAt } from "../views/bars.ts";

const tempos = [{ id: "b1", at: 0, bpm: 100, glides: false }, { id: "b2", at: 16, bpm: 100, glides: true }, { id: "b3", at: 48, bpm: 140, glides: false }];
const song = { time: new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]) };

test("a tempo holds, or glides by beats to the next, and the last one holds", () => {
  assert.deepEqual([-2, 0, 8, 16, 32, 48, 500].map((b) => tempoAt(tempos, b)), [100, 100, 100, 100, 120, 140, 140]);
  assert.equal(holds(tempos, 32).id, "b2");
});

test("a change goes to this bar if it's paused on its line, and otherwise to the next", () => {
  assert.deepEqual([changeBar(song, 16, true), changeBar(song, 16, false), changeBar(song, 17, true)], [{ bar: 5, at: 16 }, { bar: 6, at: 20 }, { bar: 6, at: 20 }]);
});
