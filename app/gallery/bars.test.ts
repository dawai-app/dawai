// Where bars and beats are in a song that goes to 7/8 and back.
import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap } from "../time/map.ts";
import { barAt, barsIn, beatFrom, page, position, startOf, through } from "../views/bars.ts";
import type { Song } from "../views/model.ts";

const at = (bar: number) => bar * 960;
const song = { bars: 20, time: new TimeMap([{ at: 0, top: 4, bottom: 4 }, { at: at(32), top: 7, bottom: 8 }, { at: at(60), top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]) } as Song;

test("bars, beats and pages across the change", () => {
  assert.deepEqual([31.9, 32, 35.4, 35.5, 60].map((b) => barAt(song, b)), [8, 9, 9, 10, 17]);
  assert.deepEqual([31, 32, 32.5, 35.2, 35.5].map((b) => position(song, b)), ["8.4", "9.1", "9.2", "9.7", "10.1"]);
  assert.deepEqual([startOf(song, 9), startOf(song, 10), startOf(song, 17)], [32, 35.5, 60]);
  assert.deepEqual([33.75, 0, -1].map((b) => through(song, b)), [0.5, 0, 0]);
  assert.deepEqual([page(song, 33, 4), page(song, 31, 4), page(song, 0, 16)], [[32, 46], [16, 32], [0, 60]]);
  assert.deepEqual(barsIn(song, [31, 36]).map((b) => [b.bar, b.at]), [[8, 28], [9, 32], [10, 35.5]]);
});

test("a beat at a time, there and back, across the change", () => {
  const on = [30.2]; // partway through a beat
  while (on.at(-1)! < 36) on.push(beatFrom(song, on.at(-1)!, 1));
  assert.deepEqual(on.slice(1), [31, 32, 32.5, 33, 33.5, 34, 34.5, 35, 35.5, 36]);
  const back = [36];
  while (back.at(-1)! > 30) back.push(beatFrom(song, back.at(-1)!, -1));
  assert.deepEqual(back, [36, 35.5, 35, 34.5, 34, 33.5, 33, 32.5, 32, 31, 30]);
});
