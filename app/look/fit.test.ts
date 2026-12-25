import assert from "node:assert/strict";
import { test } from "node:test";
import { fit, type Width } from "./fit.ts";

const box = (full: number, least = Math.min(full, 56)): Width => ({ full, least });
const boxes = [box(60), box(100), box(80), box(40)], more = () => 60;

test("the gaps give way first, then the longest names, then the last boxes", () => {
  assert.deepEqual(fit(boxes, 322, more), { gap: 14, shown: 4 });
  assert.deepEqual(fit(boxes, 304, more), { gap: 8, shown: 4 });
  assert.deepEqual(fit(boxes, 284, more), { gap: 8, shown: 4, cap: 80 }); // only the longest is cut, to as short as the next
  assert.deepEqual(fit(boxes, 232, more), { gap: 8, shown: 4, cap: 56 });
  assert.deepEqual(fit(boxes, 231, more), { gap: 8, shown: 2, cap: 95 });
});

test("what a box says about itself is never cut", () => {
  const { cap, shown } = fit([box(120, 110), box(120)], 188, more);
  assert.equal(shown, 2);
  assert.ok(cap! <= 70 && 110 + cap! + 8 <= 188, `${cap}`);
});

test("when not even one fits, all of them are in “more”", () => assert.equal(fit(boxes, 70, more).shown, 0));
