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

const T = { width: 1080, height: 1300 };
const patch = (name: RegExp): Do => (p) => p.locator(".patch .node").getByRole("button", { name }).first().dblclick({ timeout: 4000 });
const boxMenu = (name: RegExp): Do => (p) => p.locator(".patch .node").getByRole("button", { name }).first().click({ button: "right", timeout: 4000 });
const small = "view=Song&pretend&open=bass&tab=sound", boxes = "view=Sound&pretend=boxes&open=bass&tab=sound";
const sampler: Do = async (p) => {
  await patch(/^Saw(,|$)/)(p); await p.locator(".box-panel").getByText("No recording", { exact: true }).waitFor();
  await p.evaluate(() => (window as any).pretend.by("a2", { make: { id: "?s", kind: "sample", name: "rain on tin", file: "0.wav", rate: 48000, frames: 96000, channels: 1, beats: 4 } }));
  await p.locator(".box-panel").getByRole("button", { name: "+ Add a recording" }).click(); await p.getByRole("menuitem", { name: "rain on tin", exact: true }).click(); await p.waitForTimeout(300);
};
const cut = (n: number): Do => async (p) => { await sampler(p); await p.locator(".box-panel").getByRole("button", { name: /^Cut into equal parts/ }).click(); await p.getByRole("menuitem", { name: `${n} parts`, exact: true }).click(); await p.waitForTimeout(400); };
const onKeys: Do = async (p) => { await cut(4)(p); await p.locator(".box-panel").getByRole("button", { name: "Put on keys" }).click(); await p.waitForTimeout(400); };
const low = wheel(".box-panel");
const three = (n: string, ask: string, d?: Do) => { both(n, ask, d); one(`${n}-tall`, ask, d, T); };
three("patch-small", small); three("patch-boxes", boxes); three("patch-drums", "view=Sound&pretend=boxes&open=drums&tab=sound"); three("patch-large", "view=Sound&pretend=large&tab=sound");
one("empty-patch", "view=Sound&state=empty"); one("new-track", "view=Sound&pretend&tab=sound", key("Control+t"));
one("new-track-added", "view=Song&pretend&tab=sound", async (p) => { await p.getByRole("button", { name: "Add a track" }).click(); await settled(p); await p.getByRole("tab", { name: "Sound" }).first().click({ timeout: 3000 }); });
three("sampler-none", small, patch(/^Saw(,|$)/)); three("sampler-one", small, sampler); three("slices-4", small, cut(4)); three("slices-32", small, cut(32)); one("slices-32-low", small, all(cut(32), low)); three("slices-keys", small, onKeys); one("slices-keys-low", small, all(onKeys, low));
three("notesbox-panel", boxes, async (p) => { await p.locator(".patch .stack .node").first().getByRole("button").first().dblclick(); });
one("box-menu-notes", boxes, (p) => p.locator(".patch .node").first().getByRole("button").first().click({ button: "right" }), T);
one("box-menu-second", boxes, (p) => p.locator(".patch .node").nth(1).getByRole("button").first().click({ button: "right" }), T);
one("box-menu-720", boxes, (p) => p.locator(".patch .node").nth(1).getByRole("button").first().click({ button: "right" }));
one("change-to", boxes, async (p) => { await p.locator(".patch .node").nth(1).getByRole("button").first().click({ button: "right" }); await p.getByRole("menuitem", { name: "Change to…" }).click(); });
one("add", boxes, all((p) => p.locator(".patch .node").first().getByRole("button").first().click(), key("a"))); one("add-tall", boxes, all((p) => p.locator(".patch .node").first().getByRole("button").first().click(), key("a")), T);
three("panel-second", boxes, (p) => p.locator(".patch .node").nth(1).getByRole("button").first().dblclick());
one("panel-lfo", boxes, (p) => p.locator('.patch [data-part="control"] .node').first().getByRole("button").first().dblclick(), T); one("panel-lfo-720", boxes, (p) => p.locator('.patch [data-part="control"] .node').first().getByRole("button").first().dblclick());
one("connecting", boxes, async (p) => { await p.locator('.patch [data-part="control"] .node').first().getByRole("button").first().click({ button: "right" }); await p.getByRole("menuitem", { name: "Connect to…" }).click(); });
one("sending", boxes, async (p) => { await p.locator(".patch .node").nth(1).getByRole("button").first().click({ button: "right" }); await p.getByRole("menuitem", { name: "Send it to…" }).click(); });
three("recordings", "view=Sound&pretend=recordings&tab=sound"); three("recordings-panel", "view=Sound&pretend=recordings&tab=sound", (p) => p.locator(".patch .node").first().getByRole("button").first().dblclick());
for (const s of ["unjoined", "sends", "failed", "samples", "goingbox", "coming", "slow"]) one(`tab-${s}`, `view=Sound&pretend=${s}&open=bass&tab=sound`);
one("tab-lost", "view=Sound&pretend=lost&open=bass&tab=sound"); one("tab-back-two", "view=Sound&state=back-two&selected=bass&tab=sound", undefined, T);
for (const s of ["full", "rows", "boxes", "live"]) one(`state-${s}`, `view=Sound&state=${s}&tab=sound`);
one("gallery-rows", "", async (p) => { await p.locator(".control-row").first().scrollIntoViewIfNeeded(); }, W);
one("smallest", boxes, undefined, { width: 1080, height: 600 });

const g = await openGallery(), said: string[] = [];
const work = [...shots];
await Promise.all([0, 1, 2].map(async () => {
  for (let s; (s = work.shift()); ) {
    const [name, ask, size, does] = s;
    const page = await (await g.browser.newContext({ viewport: size, deviceScaleFactor: 1 })).newPage(); page.setDefaultTimeout(9000);
    await page.addInitScript(() => { const idle = () => new Promise<void>((d) => requestAnimationFrame(() => requestIdleCallback(() => d(), { timeout: 3000 }))); Object.assign(window, { settled: async () => { await document.fonts.ready; await idle(); await idle(); } }); });
    page.on("pageerror", (e) => said.push(`${name}: ERROR ${e.message.slice(0, 200)}`));
    try {
      await page.goto(`${g.url}?still&${ask}`); await page.locator(ask ? "main" : "body").waitFor(); await settled(page); await page.waitForTimeout(ask.includes("pretend=") ? 700 : 150);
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
