// Throwaway: pictures of every screen for the polish pass (#1500). Never merged.
import { mkdirSync, writeFileSync } from "node:fs";
import type { Page } from "playwright";
import { openGallery, settled } from "./open.ts";
const out = process.env.SHOTS!; mkdirSync(out, { recursive: true });
const S = { width: 1080, height: 720 }, W = { width: 1440, height: 900 };
type Do = (p: Page) => Promise<unknown>;
const b = (name: string | RegExp, exact = true): Do => (p) => p.getByRole("button", { name, exact }).first().click({ timeout: 4000 });
const tab = (name: string): Do => (p) => p.getByRole("tab", { name }).first().click({ timeout: 4000 });
const right = (sel: string): Do => (p) => p.locator(sel).first().click({ button: "right", timeout: 4000 });
const key = (k: string): Do => (p) => p.keyboard.press(k);
const all = (...d: Do[]): Do => async (p) => { for (const x of d) { await x(p); await settled(p); } };
const hoverAt = (sel: string): Do => (p) => p.locator(sel).first().hover({ timeout: 4000 });
const wheel = (sel: string, y = 3000): Do => (p) => p.locator(sel).first().evaluate((e, y) => { e.scrollTop = y; }, y);
const shots: [string, string, typeof S, Do?][] = [];
const both = (n: string, ask: string, d?: Do) => { shots.push([n, ask, S, d], [`${n}-wide`, ask, W, d]); };
const one = (n: string, ask: string, d?: Do, s = S) => shots.push([n, ask, s, d]);
const at = (x: number, y: number): Do => (p) => p.mouse.click(x, y, { button: "right" });
const L = { width: 1080, height: 600 };
const each = (n: string, ask: string, d?: Do) => { shots.push([n, ask, W, d], [`${n}-small`, ask, L, d]); };
for (const v of ["Song", "Clips", "Sound"]) { each(`first-${v}`, `view=${v}&pretend&layout=first`); each(`large-${v}`, `view=${v}&pretend=large&layout=first`); each(`full-${v}`, `view=${v}&state=full&layout=first`); each(`empty-${v}`, `view=${v}&state=empty&layout=first`); }
const sound: Do = tab("Sound");
each("song-panel", "view=Song&pretend&layout=first", all((p) => p.locator(".song-track .track-name").first().click({ timeout: 4000 }), sound));
each("song-automation", "view=Song&pretend&layout=first", all((p) => p.locator(".song-track .track-name").first().click({ timeout: 4000 }), tab("Automation")));
each("clips-sound", "view=Clips&pretend=boxes&layout=first&open=bass&tab=sound");
each("master-tab", "view=Clips&pretend=master", tab("Master")); each("about-tab", "view=Song&pretend", tab("About"));
each("browser", "view=Song&pretend=recordings", (p) => p.locator(".topbar").getByRole("button", { name: /^Browser/ }).first().click({ timeout: 4000 }));
each("fade", "view=Song&pretend", all(right('.pinned [role="slider"]'), (p) => p.getByRole("menuitem", { name: "Fade to…" }).click({ timeout: 4000 })));
each("mapped-menu", "view=Clips&pretend=boxes&open=bass&tab=sound", right('.editor [role="slider"]'));
each("capture", "view=Song&pretend", (p) => p.locator(".topbar").getByRole("button", { name: /^Capture/ }).first().click({ timeout: 4000 }));
each("tempo", "view=Song&pretend", (p) => p.locator(".topbar").getByRole("button", { name: /bpm/ }).first().click({ timeout: 4000 }));
each("songs", "view=Song&pretend", key("Control+o")); one("keys", "view=Song&pretend", key("?"), W);
for (const s of ["failing", "failed", "lost", "stopped", "silent", "loops", "coming", "sends"]) each(`p-${s}`, `view=${s === "sends" ? "Clips" : "Song"}&pretend=${s}`);
each("bar-crowded", "view=Song&state=solo-long&unsaved&loop=on&volume=muted&people=many"); one("no-connect", "view=Song&pretend&agents=0&layout=first", undefined, W);

const g = await openGallery(), said: string[] = [];
const work = [...shots];
await Promise.all([0, 1, 2].map(async () => {
  for (let s; (s = work.shift()); ) {
    const [name, ask, size, does] = s;
    const page = await (await g.browser.newContext({ viewport: size, deviceScaleFactor: 1 })).newPage(); page.setDefaultTimeout(9000);
    await page.addInitScript(() => { const idle = () => new Promise<void>((d) => requestAnimationFrame(() => requestIdleCallback(() => d(), { timeout: 3000 }))); Object.assign(window, { settled: async () => { await document.fonts.ready; await idle(); await idle(); } }); });
    page.on("pageerror", (e) => said.push(`${name}: ERROR ${e.message.slice(0, 200)}`));
    try {
      await page.goto(`${g.url}?still&${ask}`); await page.locator("main").waitFor(); await settled(page); await page.waitForTimeout(ask.includes("pretend=") ? 700 : 150);
      try { await does?.(page); await settled(page); await page.waitForTimeout(150); } catch (e) { said.push(`${name}: ${String(e).slice(0, 160).replace(/\n/g, " ")}`); }
      await page.screenshot({ path: `${out}/${name}.jpg`, type: "jpeg", quality: 82 });
      // Words cut off, small things to press, and lettering that's too small: what the eye misses.
      said.push(...(await page.evaluate(() => {
        const r: string[] = [];
        for (const e of document.querySelectorAll<HTMLElement>("button, [role=slider], [role=tab], select, input, a")) { const q = e.getBoundingClientRect(); if (e.checkVisibility() && q.width && (q.width < 24 || q.height < 24)) r.push(`small ${Math.round(q.width)}x${Math.round(q.height)} ${(e.getAttribute("aria-label") ?? e.textContent ?? "").slice(0, 40)} .${e.className}`); }
        for (const e of document.querySelectorAll<HTMLElement>("body *")) if (e.childNodes.length === 1 && e.firstChild!.nodeType === 3 && e.checkVisibility() && getComputedStyle(e).overflow !== "visible" && e.scrollWidth > e.clientWidth + 1) r.push(`cut "${e.textContent!.slice(0, 50)}" ${e.clientWidth}/${e.scrollWidth} .${e.className}`);
        return [...new Set(r)].slice(0, 25);
      })).map((x) => `${name}: ${x}`));
    } catch (e) { said.push(`${name}: FAILED ${String(e).slice(0, 200).replace(/\n/g, " ")}`); }
    await page.context().close();
  }
}));
writeFileSync(`${out}/said.txt`, said.sort().join("\n"));
await g.close();
console.log(`${shots.length} pictures`);
