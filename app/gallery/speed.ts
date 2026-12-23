// How long our own code takes for each frame of the largest songs, in milliseconds of processor time.
// `node gallery/speed.ts` times them all. Add addresses to time others, such as "view=Song&state=full".
import type { Browser } from "playwright";
import { openGallery } from "./open.ts";

/** The largest songs, and the most each may take. */
export const LIMITS = {
  "view=Song&state=big": 4,
  "view=Song&state=big&move=zoom": 8,
  "view=Song&state=big&move=scroll": 8,
  "view=Clips&state=long": 8,
};

const FRAMES = 40; // in one stretch: more than half a second, so there's always a beat in it, when React looks again

/** The quickest of several stretches: other programs on a busy machine only ever make one slower. It stops at the first
 *  under `enough`. */
export async function speed(browser: Browser, url: string, ask: string, enough = 0, stretches = 6) {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  // Without a graphics chip, the processor does the chip's work inside these calls, and we'd be timing that. All the
  // rest is real, also handing the notes over. How long the chip takes is measured on the Mac.
  await page.addInitScript(() => {
    CanvasRenderingContext2D.prototype.drawImage = () => {};
    WebGL2RenderingContext.prototype.drawArrays = () => {};
    OffscreenCanvas.prototype.transferToImageBitmap = () => ({ close() {} }) as ImageBitmap;
  });
  await page.goto(`${url}?${ask}`);
  await page.locator("main").waitFor();
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("Performance.enable", { timeDomain: "threadTicks" });
  const used = async () => (await devtools.send("Performance.getMetrics")).metrics.find((m) => m.name === "ScriptDuration")!.value * 1000;
  const pass = () => page.evaluate((n) => new Promise<void>((done) => { const next = () => (n-- ? requestAnimationFrame(next) : done()); next(); }), FRAMES);
  await pass(); // the first pictures, and the code getting up to speed
  const each: number[] = [];
  for (let i = 0; i < stretches && !(Math.min(...each) < enough); i++) {
    const before = await used();
    await pass();
    each.push((await used() - before) / FRAMES);
  }
  await page.context().close();
  return { best: Math.min(...each), each };
}

if (import.meta.main) {
  const gallery = await openGallery(), asked = process.argv.slice(2);
  for (const ask of asked.length ? asked : [...Object.keys(LIMITS), "view=Song&state=usual", "view=Song&state=big&open=t5", "view=Clips&state=clips"]) {
    const { best, each } = await speed(gallery.browser, gallery.url, ask);
    console.log(ask.padEnd(34), best.toFixed(2), "ms a frame. Each stretch:", each.map((n) => n.toFixed(1)).join(" "));
  }
  await gallery.close();
}
