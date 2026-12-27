// Throwaway: pictures of a drawing. Never merged.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chromium, type Page } from "playwright";
const out = process.env.SHOTS!; mkdirSync(out, { recursive: true });
const b = await chromium.launch(), said: string[] = [], file = "file://" + join(import.meta.dirname, "bar.html");
const right = async (p: Page, sel: string, item: string) => { if (sel === drive) await p.locator('.rail2 .tn:has-text("Dub echo")').click(); await p.locator(sel).first().click({ button: "right" }); await p.locator("#pop").getByRole("button", { name: item, exact: true }).click(); };
const lfo = '[data-modbox] header .grip:text-is("LFO")', drive = '.graph [data-box] header .grip:text-is("Echo")', kn = (d: string, n: string) => `.graph .dv:has(.grip:text-is("${d}")) .kn[aria-label^="${n}"]`;
const k5 = (p: Page, i: number) => p.locator(`.mrowtop .kn[data-set="macro:${i}"]`);
const size1 = (p: Page) => p.viewportSize()!.height;
const all = (p: Page) => p.evaluate(() => (0, eval)("JSON.stringify(song.macros.map((m)=>+m.v.toFixed(2)))"));
const do3 = async (p: Page) => { for (const i of [1, 2, 3]) await k5(p, i).click({ modifiers: ["Shift"] }); };
const shots: [string, string, (p: Page) => Promise<unknown>][] = [
  ["1-hover", "view=clips&pins=1", (p) => k5(p, 1).hover()],
  ["1b-hover-button", "view=song", (p) => p.locator('[data-f="pop:catch"]').first().hover()],
  ["1c-tab", "view=clips", async (p) => { await p.locator(".playb").focus(); await p.keyboard.press("Tab"); await p.keyboard.press("Tab"); }],
  ["2-lfo", "view=sound", async (p) => { await right(p, lfo, "Map to…"); await p.mouse.move(700, 420); }],
  ["3-lfo-over", "view=sound", async (p) => { await right(p, lfo, "Map to…"); await p.locator(kn("Drive", "Tone")).hover(); }],
  ["3b-lfo-done", "view=sound", async (p) => { await right(p, lfo, "Map to…"); await p.locator(kn("Drive", "Tone")).click(); }],
  ["3c-lfo-shift", "view=sound", async (p) => { await right(p, lfo, "Map to…"); await p.locator(kn("Drive", "Tone")).click({ modifiers: ["Shift"] }); await p.locator(kn("Filter", "Drive")).hover(); }],
  ["4-out", "view=sound", (p) => right(p, drive, "Change output…")],
  ["5-out-over", "view=sound", async (p) => { await right(p, drive, "Change output…"); await p.locator('.graph .dv:has(.grip:text-is("Tape"))').hover(); }],
  ["6-out-done", "view=sound", async (p) => { await right(p, drive, "Change output…"); await p.locator('.graph .dv:has(.grip:text-is("Tape"))').click(); }],
  ["6b-send-done", "view=sound", async (p) => { await right(p, drive, "Add send…"); await p.locator(".graph .gn.end").click(); }],
  ["6c-out-keys", "view=sound", async (p) => { await right(p, drive, "Change output…"); await p.keyboard.press("Tab"); await p.keyboard.press("Tab"); }],
  ["6d-out-escape", "view=sound", async (p) => { await right(p, drive, "Change output…"); await p.keyboard.press("Escape"); }],
  ["7-several", "view=clips&pins=1", do3],
  ["8-several-turned", "view=clips&pins=1", async (p) => { const a = await all(p); await do3(p); const r = (await k5(p, 1).boundingBox())!; await p.mouse.move(r.x + 15, r.y + 20); await p.mouse.down(); await p.mouse.move(r.x + 15, r.y - 12, { steps: 4 }); await p.mouse.up(); return `${a} -> ${await all(p)}`; }],
  ["9b-remove-button", "view=clips&pins=1", async (p) => { await do3(p); await p.locator(".foot").getByRole("button", { name: "Remove" }).click(); const a = await all(p); await p.locator("#note").getByRole("button", { name: "Undo" }).click(); return `${a} -> undo ${await all(p)}`; }],
  ["10-levels", "view=clips", async (p) => {
    const l = (i: number) => p.locator('.cols .fd[data-set^="level:"]').nth(i), at = () => p.evaluate(() => (0, eval)("JSON.stringify(song.tracks.slice(0,4).map((t)=>+t.level.toFixed(2)))"));
    if (size1(p) < 700) await p.keyboard.press("Escape");
    const a = await at(); for (const i of [0, 1, 3]) await l(i).click({ modifiers: ["Shift"] });
    const r = (await l(1).boundingBox())!; await p.mouse.move(r.x + 5, r.y + 40); await p.mouse.down(); await p.mouse.move(r.x + 5, r.y + 56, { steps: 4 }); await p.mouse.up(); return `${a} -> ${await at()}`; }],
  ["11-kinds", "view=clips&pins=1", async (p) => { await do3(p); await p.locator('.cols .fd[data-set^="level:"]').first().click({ modifiers: ["Shift"] }); }],
  ["12-side", "view=sound", async (p) => { await right(p, '.graph [data-box] header .grip:text-is("Compressor")', "Sidechain…"); await p.locator('.rail2 .tn:has-text("Snare")').hover(); }],
  ["13-side-done", "view=sound", async (p) => { await right(p, '.graph [data-box] header .grip:text-is("Compressor")', "Sidechain…"); await p.locator('.rail2 .tn:has-text("Snare")').click(); }],
  ["song", "view=song", async () => {}], ["clips", "view=clips", async () => {}], ["sound", "view=sound", async () => {}],
  ["song-open", "view=song", (p) => p.locator('.song .tn:has-text("Bass")').first().click()],
  ["song-mixer", "view=song", (p) => p.locator('[data-do="fopen:mixer"]').first().click()],
];
const work = shots.flatMap((s) => (["large", "small"] as const).map((z) => [...s, z] as const));
await Promise.all([0, 1, 2].map(async () => { for (let s; (s = work.shift()); ) {
  const [name, ask, does, size] = s, n = `${name}-${size}`, p = await b.newPage({ viewport: { width: size === "small" ? 1100 : 1460, height: size === "small" ? 680 : 960 } }); p.setDefaultTimeout(4000);
  p.on("pageerror", (e) => said.push(`${n}: ERROR ${e.message}`));
  try { await p.goto(`${file}#${ask}&size=${size}`); await p.waitForTimeout(300); if (ask.includes("pins") && size === "small") await p.locator('[data-do="pins"]').click(); const r = await does(p); if (typeof r === "string") said.push(`${n}: ${r}`); } catch (e) { said.push(`${n}: ${String(e).slice(0, 300)}`); }
  await p.waitForTimeout(200); said.push(`${n}: bar "${(await p.locator(".foot").innerText().catch(() => "none")).replace(/\s+/g, " ")}"`); await p.locator("#win").screenshot({ path: `${out}/${n}.png` }); await p.close();
} }));
writeFileSync(`${out}/said.txt`, said.sort().join("\n")); await b.close();
