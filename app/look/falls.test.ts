import assert from "node:assert/strict";
import { test } from "node:test";
import { EMPTY, falls, type Shown } from "./falls.ts";

/** One loud moment and then silence, at so many frames a second. Gives what's shown after each of these times. */
function after(times: number[], frames: number) {
  let shown: Shown = falls(EMPTY, 1, 0), n = 0;
  return times.map((time) => {
    while (((n + 1) * 1000) / frames <= time + 0.001) shown = falls(shown, 0, (++n * 1000) / frames);
    return shown;
  });
}

test("a meter goes up at once and falls by time, not by frames", () => {
  const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 0.001, `${a} isn't ${b}`);
  const times = [400, 800, 900, 1600, 2300];
  for (const frames of [60, 120]) {
    const [half, empty, staying, falling, over] = after(times, frames) as [Shown, Shown, Shown, Shown, Shown];
    near(half.bar, 0.5);
    near(empty.bar, 0);
    near(staying.peak, 1);
    near(falling.peak, 0.5);
    near(over.peak, 0);
  }
  const low = falls(EMPTY, 0.2, 0);
  assert.equal(falls(low, 0.9, 16).bar, 0.9, "up in the same frame");
  // It never falls below what it reads.
  assert.equal(falls(falls(EMPTY, 1, 0), 0.99, 100).bar, 0.99);
  // After a stretch without frames it shows what's true now, the line too.
  const back = falls(falls(EMPTY, 1, 0), 0.1, 5000);
  assert.deepEqual([back.bar, back.peak], [0.1, 0.1]);
});
