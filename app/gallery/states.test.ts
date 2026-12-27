// Song, Clips and Sound in every state: readable, reached by keyboard, and nothing covers anything else. The other half is in
// more-states.test.ts, so that the two run side by side.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SHOWS, everyOne } from "./every.ts";
import { theGallery } from "./open.ts";

const gallery = theGallery();

const states = ["usual", "clips", "trouble", "full", "empty", "stopped"].flatMap((s) => ["Song", "Clips", "Sound"].map((v) => `view=${v}&state=${s}`));
test("every view, in every state", { concurrency: 5 }, (t) => everyOne(gallery, t, [...states, "view=Sound&state=rows", "view=Song&open=bass", "view=Song&state=full&open=t0", "view=Song&state=full&open=t0&tab=automation", "view=Song&state=stopped&open=bass", "view=Song&state=trouble&open=bass", "view=Song&state=notes&open=lead", "view=Song&state=notes&open=voice", "view=Song&state=lanes&open=bass&tab=automation", "view=Song&open=bass&tab=fills", ...["waiting", "waiting&paused", "refused", "clips12", "away", "knobs", "twenty", "crowd", "full&paused", "usual&said=late", ...Object.keys(SHOWS), ...["kept-replaced", "kept-all", "kept-five", "keep-nothing", "keep-written"].map((s) => `usual&said=${s}`)].map((s) => `view=Song&state=${s}`)]).then(() => {}));

test("no cable in Sound goes behind anything, in every state", { concurrency: 3 }, async (t) => {
  await Promise.all(["usual", "full", "trouble", "boxes", "rows"].map((state) => t.test(state, async () => {
    const { page } = await gallery.open(`view=Sound&state=${state}`);
    await page.locator(".sound-rows .cable").first().waitFor();
    const { cables, hidden } = await page.evaluate(async () => {
      const hidden = new Set<string>(), rows = document.querySelector(".sound-rows")!.parentElement!;
      let cables = 0;
      for (let at = 0; ; at += 23) { // however far it's scrolled
        rows.scrollTo(0, at);
        await (window as unknown as { settled: () => Promise<void> }).settled();
        // Only as much of each as is in sight: what has scrolled away is still somewhere, under the road.
        const seen = rows.getBoundingClientRect(), things = [...document.querySelectorAll(".sound-rows .source, .sound-rows [data-node], .road, .pinned .face")].map((e) => { const r = e.getBoundingClientRect(), own = !e.closest(".sound-rows"); return { name: e.textContent || e.className, r: { left: r.left, right: r.right, top: own ? r.top : Math.max(r.top, seen.top), bottom: own ? r.bottom : Math.min(r.bottom, seen.bottom) } }; });
        for (const c of document.querySelectorAll<SVGPathElement>(".sound-rows .cable")) {
          cables++;
          for (let d = 0, all = c.getTotalLength(); d < all; d += 2) {
            const p = c.getPointAtLength(d);
            for (const { name, r } of things) if (p.x > r.left + 1 && p.x < r.right - 1 && p.y > r.top + 1 && p.y < r.bottom - 1) hidden.add(`scrolled ${at}: behind ${name}`);
          }
        }
        if (rows.scrollTop < at) return { cables, hidden: [...hidden] };
      }
    });
    assert.ok(cables >= 3, `${cables} cables to measure`);
    assert.deepEqual(hidden, []);
    await gallery.done(page);
  })));
});
