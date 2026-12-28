import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { eqDb, eqValues, EQ, type EqId } from "./eq.ts";

const NEW = { low_cut: 20, low: 0, low_at: 100, low_mid: 0, low_mid_at: 400, low_mid_width: 12, high_mid: 0, high_mid_at: 2500, high_mid_width: 12, high: 0, high_at: 8000 };
const pairs = (words: string) => words.trim().split(" ").map((w) => w.split("=") as [string, string]);

// The sound's own test holds the same lines to within 0.4 dB of what it measures.
test("the drawn curve is the one in the table the sound is held to", () => {
  for (const line of readFileSync(new URL("../../crates/nodes/eq-curve.txt", import.meta.url), "utf8").trim().split("\n").slice(1)) {
    const [set, tones] = line.split(": ") as [string, string], v = { ...NEW, ...Object.fromEntries(pairs(set).map(([k, x]) => [k, Number(x)])) };
    for (const [hz, db] of pairs(tones)) assert.ok(Math.abs(eqDb(v, Number(hz)) - Number(db)) < 0.1, `${set} at ${hz} Hz: ${eqDb(v, Number(hz))}, not ${db}`);
  }
});

test("a knob's place is its value, a pitch going by times", () => {
  const v = eqValues(() => 0.5);
  assert.equal(v.low, 0);
  assert.ok(Math.abs(v.low_mid_at - Math.sqrt(20 * 20000)) < 1e-6);
  assert.equal(eqValues((id: EqId) => (id === "high_at" ? 0 : 1)).high_at, EQ.high_at[0]);
});
