import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap } from "../time/map.ts";
import { back, on, said } from "../views/stops.ts";

const time = new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]);
const beat = (bar: number) => (bar - 1) * 4; // where a bar starts, in quarter notes
const section = (name: string, bar: number) => ({ id: name, name, at: beat(bar), bar: bar - 1, bars: 8 });
const sectioned = { time, bars: 40, sections: [section("Main", 9), section("Quiet", 25)], loop: {} };
const plain = { ...sectioned, sections: [] };
const loops = (from: number, to: number, round = true) => ({ now: { from: beat(from), to: beat(to), on: round } });

test("back goes to the start of the section, and from there to the one before", () => {
  assert.equal(said(back(sectioned, beat(11) + 1, false)), "Main, bar 9");
  assert.equal(said(back(sectioned, beat(9) + 1, false)), "Main, bar 9", "paused, anywhere past its start");
  assert.equal(said(back(sectioned, beat(9), false)), "Bar 1");
  assert.equal(said(back(sectioned, beat(9) + 3, true)), "Bar 1", "playing, less than a bar in");
  assert.equal(said(back(sectioned, beat(10), true)), "Main, bar 9", "playing, a bar in");
  assert.equal(said(back(sectioned, 0, false)), "Bar 1");
});

test("on goes to the next section, and after the last one nowhere", () => {
  assert.equal(said(on(sectioned, 0)!), "Main, bar 9");
  assert.equal(said(on(sectioned, beat(9))!), "Quiet, bar 25");
  assert.equal(on(sectioned, beat(25)), undefined);
});

test("without sections they go by 8 bars", () => {
  assert.equal(back(plain, beat(20), false).bar, 17);
  assert.equal(back(plain, beat(17), false).bar, 9);
  assert.equal(on(plain, beat(1))!.bar, 9);
  assert.equal(on(plain, beat(33)), undefined);
  assert.equal(back({ ...plain, bars: 4 }, beat(30), false).bar, 25, "also past the last bar with music");
});

test("while bars go round, their start is a place, and back goes no further", () => {
  const round = { ...sectioned, loop: loops(13, 17) };
  assert.equal(back(round, beat(15), false).bar, 13);
  assert.equal(back(round, beat(13), false).bar, 13);
  assert.equal(back(round, beat(13) + 1, true).bar, 13);
  assert.equal(on(round, beat(9))!.bar, 13);
  assert.equal(back({ ...sectioned, loop: loops(13, 17, false) }, beat(13), false).bar, 9, "a loop that's off is no place");
});
