// Song, Clips and Sound in every state: readable, reached by keyboard, and nothing covers anything else. The other half is in
// more-states.test.ts, so that the two run side by side.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SHOWS, everyOne } from "./every.ts";
import { settled, theGallery } from "./open.ts";
import { wholeSong } from "./wholesong.ts";
import { problems } from "../look/check-screen.ts";

const gallery = theGallery();

const states = ["usual", "clips", "trouble", "full", "empty", "stopped"].flatMap((s) => ["Song", "Clips", "Sound"].map((v) => `view=${v}&state=${s}`));
test("every view, in every state", { concurrency: 5 }, (t) => everyOne(gallery, t, [...states, "view=Sound&state=rows", "view=Song&open=bass", "view=Song&state=full&open=t0", "view=Song&state=full&open=t0&tab=automation", "view=Song&state=stopped&open=bass", "view=Song&state=trouble&open=bass", "view=Song&state=notes&open=lead", "view=Song&state=notes&open=voice", "view=Song&state=lanes&open=bass&tab=automation", "view=Song&open=bass&tab=fills", ...["waiting", "waiting&paused", "refused", "clips12", "away", "knobs", "twenty", "crowd", "full&paused", "usual&said=late", ...Object.keys(SHOWS), ...["kept-replaced", "kept-all", "kept-five", "keep-nothing", "keep-written"].map((s) => `usual&said=${s}`)].map((s) => `view=Song&state=${s}`)]).then(() => {}));

test("the whole song is readable in every state", { concurrency: 3 }, async (t) => {
  await Promise.all(["usual", "full", "trouble", "boxes", "rows"].map((state) => t.test(state, async () => {
    const { page, faults } = await gallery.open(`view=Sound&state=${state}`);
    await wholeSong(page);
    await settled(page);
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  })));
});
