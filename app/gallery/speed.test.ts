// The largest songs draw quickly, and one picture that fails spoils no other.
import assert from "node:assert/strict";
import { test } from "node:test";
import { openGallery } from "./open.ts";
import { LIMITS, speed } from "./speed.ts";

test("the largest songs", async (t) => {
  const gallery = await openGallery();
  t.after(() => gallery.close());

  for (const [ask, limit] of Object.entries(LIMITS)) await t.test(`${ask}: under ${limit} ms of our own code a frame`, async () => {
    const { best, each, sent, drawn } = await speed(gallery.browser, gallery.url, ask, limit, 12);
    assert.ok(best < limit, `${best.toFixed(1)} ms at best, of ${each.map((n) => n.toFixed(1)).join(", ")}`);
    assert.ok(drawn > 1, `only ${drawn.toFixed(1)} pictures drawn in every frame, so there was nothing to time`);
    // Standing still, pictures are kept. When another clip sounds in every lane at once, that's 30 in one frame.
    if (!ask.includes("move")) assert.ok(sent < 2, `${sent.toFixed(1)} pictures drawn again in every frame`);
  });

  await t.test("one picture that fails: the others are drawn, it's reported once, and it's tried again", async () => {
    const context = await gallery.browser.newContext({ viewport: { width: 1440, height: 900 } }), page = await context.newPage(), faults: string[] = [];
    page.on("pageerror", (e) => faults.push(e.message));
    await page.addInitScript(() => {
      const real = CanvasRenderingContext2D.prototype.drawImage as (...a: unknown[]) => void;
      let bad: HTMLCanvasElement | undefined;
      Object.assign(window, { mended: false });
      CanvasRenderingContext2D.prototype.drawImage = function (this: CanvasRenderingContext2D, ...a: unknown[]) {
        if (this.canvas.isConnected) bad ??= this.canvas;
        if (this.canvas === bad && !(window as unknown as { mended: boolean }).mended) throw new Error("not this one");
        real.apply(this, a);
      } as typeof CanvasRenderingContext2D.prototype.drawImage;
    });
    await page.goto(`${gallery.url}?still&view=Clips&state=long`);
    const empty = () => page.evaluate(async () => {
      await document.fonts.ready;
      for (let i = 0; i < 5; i++) await new Promise((done) => requestAnimationFrame(done));
      const all = [...document.querySelectorAll<HTMLCanvasElement>(".tile canvas")];
      return [all.length, all.filter((e) => !e.getContext("2d")!.getImageData(0, 0, e.width, e.height).data.some(Boolean)).length];
    });
    await page.locator(".tile canvas").first().waitFor();
    assert.deepEqual(await empty(), [240, 1]);
    assert.deepEqual(faults, ["not this one"]);
    await page.evaluate(() => Object.assign(window, { mended: true }));
    assert.deepEqual(await empty(), [240, 0]);
    assert.deepEqual(faults, ["not this one"]);
    await context.close();
  });
});
