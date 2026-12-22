import assert from "node:assert/strict";
import { test } from "node:test";
import { onFrame } from "./clock.ts";

test("one drawing that fails doesn't stop the others, and is reported once", () => {
  let next: (() => void) | undefined, moved = 0;
  const reported: unknown[] = [];
  Object.assign(globalThis, { requestAnimationFrame: (f: () => void) => { next = f; }, reportError: (e: unknown) => reported.push(e) });
  const frames = (n: number) => { while (n-- && next) { const f = next; next = undefined; f(); } };
  const stops = [onFrame(() => { throw new Error("no notes"); }), onFrame(() => { moved++; })];
  frames(5);
  assert.equal(moved, 5);
  assert.equal(reported.length, 1);
  stops.forEach((stop) => stop());
  frames(3);
  assert.equal(moved, 5);
  assert.equal(next, undefined, "nothing left to move: the clock rests");
});
