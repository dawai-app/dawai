// The largest songs draw quickly. `checks/full/look` runs this file by itself, after all the others, so nothing beside it
// makes it slower. Put anything else that measures time in here too, and nothing that doesn't.
import assert from "node:assert/strict";
import { test } from "node:test";
import { openGallery } from "./open.ts";
import { LIMITS, speed } from "./speed.ts";

// Three at a time: each has a process of its own, and they mostly wait for frames.
test("the largest songs", { concurrency: 3 }, async (t) => {
  const gallery = await openGallery();
  t.after(() => gallery.close());

  await Promise.all(Object.entries(LIMITS).map(([ask, limit]) => t.test(`${ask}: under ${limit} ms of our own code a frame`, async () => {
    const { best, each, sent, drawn } = await speed(gallery.browser, gallery.url, ask, limit, 12);
    assert.ok(best < limit, `${best.toFixed(1)} ms at best, of ${each.map((n) => n.toFixed(1)).join(", ")}`);
    assert.ok(drawn > 1, `only ${drawn.toFixed(1)} pictures drawn in every frame, so there was nothing to time`);
    // Standing still, pictures are kept. When another clip sounds in every lane at once, that's 30 in one frame.
    if (!ask.includes("move")) assert.ok(sent < 2, `${sent.toFixed(1)} pictures drawn again in every frame`);
  })));
});
