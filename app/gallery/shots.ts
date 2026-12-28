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
const any = (n: RegExp): Do => (p) => p.locator("button, [role=tab], [role=radio], label").filter({ hasText: n }).first().click({ timeout: 4000 });
for (const v of ["Song", "Clips", "Sound"]) { each(`usual-${v}`, `view=${v}&pretend&layout=first`); each(`full-${v}`, `view=${v}&state=full&layout=first`); each(`empty-${v}`, `view=${v}&state=empty&layout=first`); each(`mixing-${v}`, `view=${v}&pretend=mixing`); each(`large-${v}`, `view=${v}&pretend=large&layout=first`); }
for (const t of ["notes", "sound", "automation", "fills"]) { each(`song-${t}`, `view=Song&pretend&open=bass&tab=${t}`); each(`clips-${t}`, `view=Clips&pretend=boxes&open=bass&tab=${t}`); }
for (const v of ["Song", "Sound"]) each(`mixer-${v}`, `view=${v}&pretend=mixing`, key("x"));
each("master-sound", "view=Sound&pretend=master", key("Shift+M")); each("master-song", "view=Song&pretend=master", key("Shift+M")); each("master-clips", "view=Clips&pretend=master", key("Shift+M"));
each("loudness", "view=Clips&pretend=master", (p) => p.getByRole("button", { name: /LUFS/ }).first().click({ timeout: 4000 }));
each("whole", "view=Sound&pretend=racks", any(/^Whole song$/)); each("whole-mixing", "view=Sound&pretend=mixing", any(/^Whole song$/)); each("racks", "view=Sound&pretend=racks"); each("racks-clips", "view=Clips&pretend=racks&open=bass&tab=sound"); each("unjoined", "view=Sound&pretend=unjoined"); each("boxes", "view=Sound&pretend=boxes"); each("back", "view=Sound&state=back"); each("goingbox", "view=Sound&pretend=goingbox"); each("coming-sound", "view=Sound&pretend=coming");
each("device-menu", "view=Sound&pretend", right(".node [data-item]")); each("device-panel", "view=Sound&pretend", sel(".node > [data-item]")); each("knob-menu", "view=Sound&pretend", right('.node [role="slider"]')); each("track-menu", "view=Song&pretend", right(".song-track .track-name")); each("clip-menu", "view=Clips&pretend", right(".grid [data-clip], .clip"));
each("picking", "view=Sound&pretend=boxes", all(right('.node [role="slider"]'), item("Map to macro…")));
each("several", "view=Clips&pretend&layout=first", shift('.pinned [role="slider"]', 2)); each("several-dev", "view=Sound&pretend", shift('.node [role="slider"]', 2));
each("browser", "view=Song&pretend=recordings", top(/^Browser/)); each("savedracks", "view=Song&pretend=savedracks", top(/^Browser/)); each("folders", "view=Song&pretend=folders", all(top(/^Browser/), any(/^Folders$/))); each("saved-hover", "view=Song&pretend=savedracks", all(top(/^Browser/), (p) => p.getByText("Growl").first().hover({ timeout: 4000 })));
each("agents-open", "view=Song&pretend=coming"); each("log", "view=Song&state=log"); each("connect", "view=Song&pretend", top(/^Connect/)); each("you", "view=Song&pretend", top(/^You/)); each("songs", "view=Song&pretend", key("Control+o")); each("keys", "view=Song&pretend", key("?")); each("about", "view=Song&pretend", all(key("Control+o"), b(/^About this song/))); each("export", "view=Song&pretend", all(key("Control+o"), b(/^Export/)));
each("tempo", "view=Song&pretend", top(/bpm/)); each("capture", "view=Song&pretend", top(/^Capture/)); each("add-track", "view=Song&pretend", b(/^\+ Track/)); each("add-device", "view=Sound&pretend", b(/^\+ Add/)); each("add-clips", "view=Clips&pretend=mixing", b(/^\+ Add/));
for (const s of ["lost", "stopped", "fault", "failing", "failed", "busy", "damaged", "quiet", "loops"]) each(`p-${s}`, `view=Song&pretend=${s}`);
each("failed-Sound", "view=Sound&pretend=failed"); each("trouble-Clips", "view=Clips&state=trouble"); each("sends-Clips", "view=Clips&pretend=sends"); each("off-Song", "view=Song&state=off"); each("live-Clips", "view=Clips&state=live&said=kept"); each("sevens", "view=Song&state=sevens"); each("waiting", "view=Clips&state=waiting"); each("bar-crowded", "view=Song&state=solo-long&unsaved&loop=on&volume=muted&people=many"); each("record", "view=Song&pretend&paused", top(/^Record/));
each("picktrack", "view=Sound&pretend", all(right(".node [data-item]"), item("Move to…")));
each("eq", "view=Sound&state=full", all((p) => p.locator(".node > [data-item]").filter({ hasText: /^EQ/ }).first().dblclick({ timeout: 4000 })));
each("clip-menu2", "view=Clips&pretend", right(".tile"));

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
