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
for (const v of ["Song", "Clips", "Sound"]) {
  both(`${v}-full`, `view=${v}&state=full`); both(`${v}-empty`, `view=${v}&state=empty`); both(`${v}-real`, `view=${v}&pretend=large`);
  one(`${v}-usual`, `view=${v}`); one(`${v}-trouble`, `view=${v}&state=trouble`); one(`${v}-big`, `view=${v}&state=big`); one(`${v}-long`, `view=${v}&state=long`);
  one(`${v}-off`, `view=${v}&state=off`); one(`${v}-live`, `view=${v}&state=live`); one(`${v}-stopped`, `view=${v}&state=stopped`);
}
for (const t of ["notes", "sound", "automation", "fills"]) both(`panel-${t}`, `view=Song&pretend&open=bass&tab=${t}`);
one("panel-notes-drums", "view=Clips&state=notes&selected=perc&tab=notes"); one("panel-notes-hats", "view=Clips&state=notes&selected=hats&tab=notes");
one("panel-auto-lanes", "view=Song&state=lanes&open=bass&tab=automation"); one("panel-auto-drawn", "view=Song&pretend=drawn&open=bass&tab=automation"); one("panel-fills-filled", "view=Song&pretend=filled&open=bass&tab=fills");
one("panel-no-clip", "view=Song&pretend=large", async (p) => { await p.getByRole("button", { name: "Add a track" }).click(); await settled(p); });
for (const t of ["Sounds", "Master", "About"]) { both(`right-${t}`, "view=Song&pretend", tab(t)); one(`right-${t}-empty`, "view=Song&state=empty", tab(t)); }
one("right-master-mastered", "view=Sound&pretend=master", tab("Master")); one("right-master-low", "view=Sound&pretend=master", all(tab("Master"), wheel('.side [role="tabpanel"], .side .scrolls')));
one("right-export", "view=Song&pretend", all(tab("Master"), b("Export WAV…"))); one("right-export-wide", "view=Song&pretend", all(tab("Master"), b("Export WAV…")), W);
one("right-measured", "view=Song&pretend", all(tab("Master"), b("Measure"))); one("right-master-trouble", "view=Clips&state=trouble", tab("Master"));
one("right-log", "view=Song&state=log"); one("right-log-wide", "view=Song&state=log", undefined, W); one("right-changed", "view=Song&state=changed"); one("right-refused", "view=Song&state=refused");
one("right-addplayer", "view=Song&pretend", b("Add player")); one("right-addplayer-open", "view=Song&pretend&open=bass", b("Add player"));
both("connect-first", "view=Song&pretend&agents=0", b("Connect an agent")); one("connect-another", "view=Song&pretend", (p) => p.locator(".topbar").getByRole("button", { name: /Connect/ }).first().click({ timeout: 4000 }));
one("songs", "view=Song&pretend", key("Control+o")); one("tempo", "view=Song&pretend", (p) => p.locator(".topbar").getByRole("button", { name: /bpm/ }).first().click({ timeout: 4000 }));
one("menu-track", "view=Song&pretend", right(".song-track .track-name")); one("menu-clip", "view=Song&pretend", right(".song-track .clip")); one("menu-knob", "view=Song&pretend", right('.bigs [role="slider"]')); one("menu-box", "view=Sound&pretend&open=bass&tab=sound", right(".sound-row [data-box] button")); one("menu-tile", "view=Clips&pretend", right(".tile:not(.empty)"));
one("menu-section", "view=Song&pretend", right(".sections button, .section")); one("add-list", "view=Sound&pretend&open=bass&tab=sound", key("a")); one("keep", "view=Song", b("Keep what I’m hearing")); one("record", "view=Song&pretend", b("Record moves"));
one("bar-crowded", "view=Song&state=solo-long&unsaved&loop=on&volume=muted&people=many"); one("bar-loops", "view=Song&pretend=loops"); one("bar-tempo", "view=Song&state=tempo-you&unsaved&soloed=bass&loop=now"); one("bar-agents", "view=Song&pretend=later&agents=5");
for (const s of ["failing", "damaged", "busy", "failed", "lost", "away", "other", "slow", "fault", "stopped", "silent", "quiet", "refuses", "taken", "going", "goingbox", "goingclip", "coming", "undone", "recordings", "sampled", "samples", "sends", "boxes", "unjoined", "covered"]) one(`p-${s}`, `view=${/box|unjoin|send/.test(s) ? "Sound" : s === "goingclip" ? "Clips" : "Song"}&pretend=${s}`);
for (const s of ["opening", "newer"]) one(`open-${s}`, `view=Song&state=${s}`);
one("open-stuck", "view=Song&pretend=damagedsong"); 
for (const s of ["boxes", "rows", "back-two"]) one(`sound-${s}`, `view=Sound&state=${s}`);
one("sound-tab-real", "view=Sound&pretend=boxes&open=bass&tab=sound"); one("sevens", "view=Song&state=sevens"); one("keep-moss", "view=Clips&state=keep-moss", b("Keep what I’m hearing"));
one("song-smallest", "view=Song&pretend=large", undefined, { width: 1080, height: 600 }); one("clips-smallest", "view=Clips&pretend=large", undefined, { width: 1080, height: 600 }); one("very-wide", "view=Song&pretend=large", undefined, { width: 1920, height: 1080 });

one("keys", "view=Song&pretend", key("?")); one("keys-sound", "view=Sound&pretend&open=bass&tab=sound", key("?"));
one("songs-copy", "view=Song&pretend", all(key("Control+o"), b(/^Make a copy/))); one("box-panel", "view=Sound&pretend=boxes&open=bass&tab=sound", all((p) => p.locator('.patch [data-box-id] button').first().dblclick({ timeout: 4000 })));
one("tools-more", "view=Song&pretend&open=bass&tab=notes", b("More…"));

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
