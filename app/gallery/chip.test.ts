// The largest songs look the same whether the GPU draws the notes or a canvas does.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { openGallery } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>;
before(async () => { gallery = await openGallery(); });
after(() => gallery.close());

for (const ask of ["view=Song&state=big", "view=Song&state=big&move=part", "view=Clips&state=long", "view=Clips&state=long&selected=t5", "view=Song&state=big&open=t5"]) test(`${ask}: the same with and without a GPU`, async () => {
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
