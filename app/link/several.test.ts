import assert from "node:assert/strict";
import { test } from "node:test";
import type { SettingInfo } from "./messages.ts";
import type { Id } from "./records.ts";
import { alongWith, type Stood } from "./several.ts";
import { place } from "./units.ts";

const LEVEL = { id: "level", name: "Level", unit: "level", moves: "evenly", low: -60, high: 6, start: 0 } as unknown as SettingInfo;
const HZ = { id: "cutoff", name: "Cutoff", unit: "hz", moves: "semitones", low: 20, high: 20000, start: 1000 } as unknown as SettingInfo;
const one = (set: string, s: SettingInfo, stood: number): Stood => ({ set: set as Id, field: `set.${s.id}`, s, stood });
const nows = (all: { now: number }[]) => all.map((o) => o.now);

test("levels move by the same number of dB, stop at their ends, and keep their distances when dragged back", () => {
  const lead = one("n1", LEVEL, -10), others = [one("n2", LEVEL, -3), one("n3", LEVEL, -55)];
  assert.deepEqual(nows(alongWith(lead, others, -16, true)), [-9, -60]);
  assert.deepEqual(nows(alongWith(lead, others, 0, true)), [6, -45]);
  assert.deepEqual(nows(alongWith(lead, others, -10, true)), [-3, -55]);
  assert.deepEqual(nows(alongWith(lead, others, -60, true)), [-53, -60], "the one in the hand off");
});

test("one that's off stays off, one that's off itself moves alone, and nothing gets louder than the drag asked for", () => {
  const others = [one("n2", LEVEL, -60), one("n3", LEVEL, -12)];
  assert.deepEqual(alongWith(one("n1", LEVEL, -6), others, 6, true).map((o) => o.set), ["n3"]);
  assert.deepEqual(alongWith(one("n1", LEVEL, -60), others, -6, true), []);
  const stood = [-60, -59.9, -30, -7.19, 0, 5.5, 6];
  for (const a of stood)
    for (const b of stood)
      for (const to of stood) {
        const [moved] = alongWith(one("n1", LEVEL, a), [one("n2", LEVEL, b)], to, true);
        if (moved) assert.ok(moved.now - b <= Math.max(0, to - a) + 1e-6, `${b} with ${a} to ${to} is ${moved.now}`);
      }
});

test("knobs move by the same share of their travel, whatever their unit", () => {
  const lead = one("n1", HZ, 200), [a, b] = alongWith(lead, [one("n2", HZ, 2000), one("n3", LEVEL, -60)], 2000, false);
  assert.equal(a!.now, 20000);
  assert.equal(b, undefined, "a knob that's a level and off stays off");
  const [c] = alongWith(lead, [one("n4", LEVEL, -27)], 2000, false);
  assert.ok(Math.abs(place(LEVEL, c!.now) - place(LEVEL, -27) - 1 / 3) < 0.01, `${c!.now}`);
});
