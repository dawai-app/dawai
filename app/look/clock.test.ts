import assert from "node:assert/strict";
import { test } from "node:test";
import { afterSteps, attempt, onFrame } from "./clock.ts";

test("one drawing that fails doesn't stop the others, and is reported once", () => {
  let next: (() => void) | undefined, moved = 0;
  const reported: unknown[] = [];
  Object.assign(globalThis, { requestAnimationFrame: (f: () => void) => { next = f; }, reportError: (e: unknown) => reported.push(e) });
  const frames = (n: number) => { while (n-- && next) { const f = next; next = undefined; f(); } };
  const stops = [onFrame(() => { throw new Error("no notes"); }), onFrame(() => { moved++; })];
  frames(5);
  assert.equal(moved, 5);
  assert.equal(reported.length, 1);
  // The same for what's put off to the end of the frame. It's reported again only once it has worked in between.
  const picture = {}, went: boolean[] = [];
  let wrong = true;
  stops.push(onFrame(() => afterSteps(() => { went.push(attempt(picture, () => { if (wrong) throw new Error("no picture"); })); went.push(attempt({}, () => {})); })));
  frames(3);
  assert.deepEqual(went, [false, true, false, true, false, true]);
  assert.equal(reported.length, 2);
  wrong = false;
  frames(1);
  wrong = true;
  frames(2);
  assert.equal(reported.length, 3);
  moved = 5;
  stops.forEach((stop) => stop());
  frames(3);
  assert.equal(moved, 5);
  assert.equal(next, undefined, "nothing left to move: the clock rests");
});
