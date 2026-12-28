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

const sel = (css: string, o: object = {}): Do => (p) => p.locator(css).first().click({ timeout: 4000, ...o });
const top = (n: RegExp): Do => (p) => p.locator(".topbar").getByRole("button", { name: n }).first().click({ timeout: 4000 });
const item = (n: string | RegExp): Do => (p) => p.getByRole("menuitem", { name: n }).first().click({ timeout: 4000 });
const shift = (css: string, n: number): Do => async (p) => { for (let i = 0; i < n; i++) await p.locator(css).nth(i).click({ modifiers: ["Shift"], timeout: 4000 }); };

const said: string[] = [];
const names = (n: string, css: string): Do => async (p) => { said.push(`${n}: NAMES ` + (await p.locator(css).evaluateAll((es) => es.map((e) => `${e.tagName}.${e.className}|${e.getAttribute("role") ?? ""}|${(e.getAttribute("aria-label") ?? e.textContent ?? "").slice(0, 30)}`))).slice(0, 40).join(" ; ")); };
const sel = (css: string, o: object = {}): Do => (p) => p.locator(css).first().click({ timeout: 4000, ...o });
const top = (n: RegExp): Do => (p) => p.locator(".topbar").getByRole("button", { name: n }).first().click({ timeout: 4000 });
const item = (n: string | RegExp): Do => (p) => p.getByRole("menuitem", { name: n }).first().click({ timeout: 4000 });
const any = (n: RegExp): Do => (p) => p.locator("button, [role=tab], [role=radio], label").filter({ hasText: n }).first().click({ timeout: 4000 });
const shift = (css: string, n: number): Do => async (p) => { for (let i = 0; i < n; i++) await p.locator(css).nth(i).click({ modifiers: ["Shift"], timeout: 4000 }); };
each("whole", "view=Sound&pretend=racks", any(/^Whole song$/)); each("whole-mixing", "view=Sound&pretend=mixing", any(/^Whole song$/)); each("whole-full", "view=Sound&state=full", any(/^Whole song$/));
each("folders", "view=Song&pretend=folders", all(top(/^Browser/), any(/^Folders$/))); each("folder-open", "view=Song&pretend=folders", all(top(/^Browser/), any(/^Folders$/), names("folder-open", "main button, aside button")));
each("add-track", "view=Song&pretend", all(names("add-track", ".song button"), any(/Track$/)));
each("clip-menu", "view=Clips&pretend", all(names("clip-menu", "main [data-item], main .clips *[class*=clip]"), right("[data-clip], .clip-tile, .tile")));
each("several", "view=Clips&pretend&layout=first&pinned=1", all(names("several", "[role=slider]"), shift('.macros [role="slider"], .pins [role="slider"], [data-macro] [role="slider"]', 2)));
each("several-levels", "view=Clips&pretend=mixing", shift('[role="slider"][aria-label*="evel"]', 3));
each("hover-knob", "view=Sound&pretend", hoverAt('.node [role="slider"]'));
each("instruments", "view=Song&pretend=recordings", all(top(/^Browser/), any(/^Instruments$/))); each("this-song", "view=Song&pretend=recordings", all(top(/^Browser/), any(/^This song$/)));

const g = await openGallery();
const work = [...shots];
await Promise.all([0, 1, 2, 3].map(async () => {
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
