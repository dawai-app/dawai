// How long our own code takes for each frame of the largest songs, in milliseconds of processor time.
// `node gallery/speed.ts` times them all. Add addresses to time others, such as "view=Song&state=full".
import type { Browser } from "playwright";
import { openGallery } from "./open.ts";

/** The largest songs, and the most each may take. */
export const LIMITS = {
  "view=Song&state=big": 4,
  "view=Song&state=big&examples": 4, // with other epics' drawings over every track
  "view=Song&state=big&move=zoom": 8,
  "view=Song&state=big&move=scroll": 8,
  "view=Song&state=big&open=t5": 4, // with the note editor
  "view=Song&state=big&open=t5&tab=automation": 4,
  "view=Clips&state=long": 8,
  "view=Song&state=full&moved": 4, // 30 levels that something moves, each with its mark
  "view=Clips&state=full&moved": 8,
  "view=Clips&state=long&selected=t5&move=pitches": 8, // 2,000 notes, drawn again in every frame
  "view=Clips&state=long&selected=t5&move=pinch": 8, // the same, zoomed in and out
};

const FRAMES = 40; // in one stretch: more than half a second, so there's always a beat in it, when React looks again

/** `best`: the quickest of several stretches: other programs on a busy machine only ever make one slower. It stops at the first
 *  under `enough`. `sent`: how many pictures' notes went to the graphics chip in each frame. None, unless they changed.
 *  `drawn`: how many pictures were drawn in each: with none, nothing was timed. */
export async function speed(browser: Browser, url: string, ask: string, enough = 0, stretches = 6) {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  // Without a graphics chip, the processor does the chip's work inside these calls, and we'd be timing that. All the
  // rest is real, also handing the notes over. How long the chip takes is measured on the Mac.
  await page.addInitScript(() => {
    Object.assign(window, { sent: 0, drawn: 0 });
    CanvasRenderingContext2D.prototype.drawImage = () => { (window as unknown as { drawn: number }).drawn++; };
    WebGL2RenderingContext.prototype.drawArrays = () => { (window as unknown as { sent: number }).sent++; };
    OffscreenCanvas.prototype.transferToImageBitmap = () => ({ close() {} }) as ImageBitmap;
  });
  await page.goto(`${url}?${ask}`);
  await page.locator("main").waitFor();
  // Painting it all isn't our code, so it isn't counted. Unseen, it's not done at all.
  await page.addStyleTag({ content: "html { visibility: hidden }" });
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("Performance.enable", { timeDomain: "threadTicks" });
  const used = async () => (await devtools.send("Performance.getMetrics")).metrics.find((m) => m.name === "ScriptDuration")!.value * 1000;
  const pass = () => page.evaluate((n) => new Promise<void>((done) => { const next = () => (n-- ? requestAnimationFrame(next) : done()); next(); }), FRAMES);
  const counts = () => page.evaluate(() => { const { sent, drawn } = window as unknown as { sent: number; drawn: number }; return { sent, drawn }; });
  await page.evaluate(() => document.fonts.ready);
  await pass(); // the first pictures, and the code getting up to speed
  const each: number[] = [], first = await counts();
  for (let i = 0; i < stretches && !(Math.min(...each) < enough); i++) {
    const before = await used();
    await pass();
    each.push((await used() - before) / FRAMES);
  }
  const last = await counts(), frames = each.length * FRAMES;
  await page.context().close();
  return { best: Math.min(...each), each, sent: (last.sent - first.sent) / frames, drawn: (last.drawn - first.drawn) / frames };
}

if (import.meta.main) {
  const gallery = await openGallery(), asked = process.argv.slice(2);
  for (const ask of asked.length ? asked : [...Object.keys(LIMITS), "view=Song&state=usual", "view=Clips&state=clips"]) {
    const { best, each, sent } = await speed(gallery.browser, gallery.url, ask);
    console.log(ask.padEnd(34), best.toFixed(2), "ms a frame. Each stretch:", each.map((n) => n.toFixed(1)).join(" "), ` Sent: ${sent.toFixed(1)}`);
  }
  await gallery.close();
}
