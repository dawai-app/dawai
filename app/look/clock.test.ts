import assert from "node:assert/strict";
import { test } from "node:test";
import { afterSteps, attempt, onFrame, stir } from "./clock.ts";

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

test("once nothing has happened for a while it steps ten times a second, and on every frame again as soon as something does", (t) => {
  let next: (() => void) | undefined, time = 100_000, moved = 0;
  Object.assign(globalThis, { requestAnimationFrame: (f: () => void) => { next = f; } });
  t.mock.method(performance, "now", () => time);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  /** So many frames of the screen, 16 ms apart, and how many of them it stepped on. */
  const frames = (n: number) => {
    const before = moved;
    while (n--) {
      time += 16;
      t.mock.timers.tick(16);
      const f = next;
      next = undefined;
      f?.();
    }
    return moved - before;
  };
  const stop = onFrame(() => { moved++; });
  assert.equal(frames(100), 100, "just begun");
  frames(100); // 3.2 s since anything happened
  const still = frames(600);
  assert.ok(still > 50 && still < 100, `${still} steps in 600 frames`);
  stir();
  assert.equal(frames(100), 100, "from the next frame");
  frames(200);
  stir();
  stir();
  assert.equal(frames(10), 10, "and only once on each");
  frames(200);
  stop();
  frames(20);
  assert.equal(next, undefined, "nothing left to move: the clock rests");
});
