// How long our own code takes for each frame of the largest songs, in processor time. `node gallery/speed.ts`
import type { Browser } from "playwright";
import { openGallery } from "./open.ts";

export async function speed(browser: Browser, url: string, ask: string, frames = 120) {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await page.goto(`${url}?${ask}`);
  await page.locator("main").waitFor();
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Performance.enable", { timeDomain: "threadTicks" });
  const pass = (n: number) => page.evaluate((n) => new Promise<void>((done) => { const f = () => (n-- ? requestAnimationFrame(f) : done()); f(); }), n);
  const read = async () => Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((m) => [m.name, m.value]));
  await pass(20);
  const a = await read();
  await pass(frames);
  const b = await read(), each = (k: string) => ((b[k]! - a[k]!) * 1000) / frames;
  await page.context().close();
  return { script: each("ScriptDuration"), all: each("TaskDuration") };
}

if (import.meta.main) {
  const gallery = await openGallery();
  for (const ask of ["view=Song&state=usual", "view=Song&state=big", "view=Song&state=big&move=zoom", "view=Song&state=big&move=scroll", "view=Song&state=big&open=t5", "view=Clips&state=clips", "view=Clips&state=long"]) {
    const t = await speed(gallery.browser, gallery.url, ask);
    console.log(ask.padEnd(36), "script", t.script.toFixed(2), "all", t.all.toFixed(2));
  }
  await gallery.close();
}
