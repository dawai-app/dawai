import { mkdirSync } from "node:fs";
import { openGallery, settled } from "./open.ts";
const out = process.env.SHOTS!; mkdirSync(out, { recursive: true });
const g = await openGallery();
const sizes = [[1080, 600], [1080, 572], [1440, 600], [1080, 720], [1440, 900], [1920, 1080]] as const;
for (const [width, height] of sizes) for (const view of ["Song", "Clips", "Sound"]) {
  const page = await (await g.browser.newContext({ viewport: { width, height } })).newPage();
  await page.addInitScript(() => { const idle = () => new Promise<void>((d) => requestAnimationFrame(() => requestIdleCallback(() => d(), { timeout: 3000 }))); Object.assign(window, { settled: async () => { await document.fonts.ready; await idle(); await idle(); } }); });
  await page.goto(`${g.url}?still&view=${view}&state=off&many`); await page.locator("main").waitFor(); await settled(page);
  const see = async (when: string) => console.log(`${view} ${width}x${height} ${when}: ${JSON.stringify(await page.evaluate(() => {
    const b = document.querySelector(".autoback .button")!, r = b.getBoundingClientRect(), bigs = document.querySelector(".bigs")!, q = bigs.getBoundingClientRect(), c = document.querySelector(".macros")!.getBoundingClientRect();
    const hit = ([[r.left + 4, r.top + 4], [r.right - 4, r.bottom - 4], [(r.left + r.right) / 2, (r.top + r.bottom) / 2]] as const).map(([x, y]) => b.contains(document.elementFromPoint(x, y)));
    const whole = [...document.querySelectorAll(".bigs .macro")].filter((m) => { const k = m.getBoundingClientRect(); return k.top >= q.top - 1 && k.top + 90 <= q.bottom; }).length;
    const on = getComputedStyle(b);
    const others = [...document.querySelectorAll(".macros > *")].map((e) => { const k = e.getBoundingClientRect(); return `${e.className}:${Math.round(k.top)}-${Math.round(k.bottom)}`; });
    return { button: [r.left, r.top, r.right, r.bottom].map(Math.round), pressable: hit, columnEnds: Math.round(c.bottom), knobsShown: whole, of: document.querySelectorAll(".bigs .macro").length, scrolls: [Math.round(bigs.scrollTop), bigs.scrollHeight, bigs.clientHeight], looks: [on.color, on.backgroundColor, on.fontSize, on.fontWeight], others };
  }))}`);
  await see("at rest");
  await page.screenshot({ path: `${out}/${view}-${width}x${height}.png` });
  await page.locator(".bigs").evaluate((e) => { e.scrollTop = 99999; }); await settled(page); await see("scrolled down");
  if (view === "Song") await page.screenshot({ path: `${out}/${view}-${width}x${height}-scrolled.png` });
  const record = page.getByRole("button", { name: "Record moves" });
  if (view === "Song") { await record.click(); await settled(page); await see("recording"); }
  await page.context().close();
}
await g.close();
