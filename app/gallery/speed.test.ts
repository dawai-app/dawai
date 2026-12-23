// The largest songs draw quickly, and the GPU draws notes as a canvas does.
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

  for (const ask of ["view=Song&state=big", "view=Song&state=big&move=part", "view=Clips&state=long", "view=Clips&state=long&selected=t5", "view=Song&state=big&open=t5"]) await t.test(`${ask}: the same with and without a GPU`, async () => {
    const context = await gallery.browser.newContext({ viewport: { width: 1440, height: 900 } });
    const picture = async (gpu: boolean) => {
      const page = await context.newPage();
      await page.addInitScript((gpu) => {
        const real = OffscreenCanvas.prototype.getContext as (...a: unknown[]) => unknown;
        OffscreenCanvas.prototype.getContext = function (this: OffscreenCanvas, ...a: unknown[]) {
          const found = gpu ? real.apply(this, a) : null;
          Object.assign(window, { onGpu: !!found });
          return found;
        } as typeof OffscreenCanvas.prototype.getContext;
      }, gpu);
      await page.goto(`${gallery.url}?still&${ask}`);
      await page.waitForFunction(() => "onGpu" in window);
      assert.equal(await page.evaluate(() => (window as unknown as { onGpu: boolean }).onGpu), gpu);
      await page.evaluate(() => document.fonts.ready.then(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))));
      return (await page.screenshot()).toString("base64");
    };
    const both = [await picture(true), await picture(false)], page = await context.newPage();
    // How many values of a dot's colour are more than 8 of 255 apart. Where hundreds of faint notes share a dot, each
    // way rounds a little differently, so a few always are.
    const apart = await page.evaluate(async (both) => {
      const [a, b] = await Promise.all(both.map(async (png) => {
        const image = new Image();
        image.src = "data:image/png;base64," + png;
        await image.decode();
        const c = new OffscreenCanvas(image.width, image.height).getContext("2d")!;
        c.drawImage(image, 0, 0);
        return c.getImageData(0, 0, image.width, image.height).data;
      }));
      return a!.reduce((n, v, i) => n + Number(Math.abs(v - b![i]!) > 8), 0) / a!.length;
    }, both);
    assert.ok(apart < 0.0005, `${(apart * 100).toFixed(3)} % differs`);
    await context.close();
  });
});
