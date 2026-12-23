// How long our own code takes for each frame of the largest songs, in processor time. `node gallery/speed.ts`, or with the addresses to time
import type { Browser } from "playwright";
import { openGallery } from "./open.ts";

export async function speed(browser: Browser, url: string, ask: string, seconds = 3) {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  await page.goto(`${url}?${ask}`);
  await page.locator("main").waitFor();
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Performance.enable", { timeDomain: "threadTicks" });
  /** Lets frames go by, 120 or as many as there's time for, and says how many. */
  const pass = (seconds: number) => page.evaluate((s) => new Promise<number>((done) => {
    const end = performance.now() + s * 1000;
    let n = 0;
    const next = () => (n < 120 && (n < 5 || performance.now() < end) ? (n++, requestAnimationFrame(next)) : done(n));
    next();
  }), seconds);
  const read = async () => Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((m) => [m.name, m.value]));
  await pass(0.3);
  const a = await read();
  const frames = await pass(seconds);
  const b = await read(), each = (k: string) => ((b[k]! - a[k]!) * 1000) / frames;
  await page.context().close();
  return { script: each("ScriptDuration"), all: each("TaskDuration"), frames };
}

if (import.meta.main) {
  const gallery = await openGallery();
  const asked = process.argv.slice(2);
  for (const ask of asked.length ? asked : ["view=Song&state=usual", "view=Song&state=big", "view=Song&state=big&move=zoom", "view=Song&state=big&move=scroll", "view=Song&state=big&open=t5", "view=Clips&state=clips", "view=Clips&state=long"]) {
    const t = await speed(gallery.browser, gallery.url, ask);
    console.log(ask.padEnd(36), "script", t.script.toFixed(2), "all", t.all.toFixed(2), "frames", t.frames);
  }
  await gallery.close();
}
