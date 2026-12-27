import { chromium } from "playwright";
import { mkdirSync, existsSync } from "node:fs";
const out = process.env.SHOTS!; mkdirSync(out, { recursive: true });
const only = (process.env.ONLY ?? "a,b,c").split(",");
const browser = await chromium.launch();
const jobs = only.filter((d) => existsSync(`/tmp/tidy/design-${d}.html`)).flatMap((d) => ["large", "small"].map((size) => [d, size] as const));
await Promise.all(jobs.map(async ([d, size]) => {
  const page = await browser.newPage({ viewport: { width: 1480, height: 960 } });
  page.setDefaultTimeout(4000);
  page.on("pageerror", (e) => console.log(d, size, "ERROR", e.message));
  page.on("request", (r) => { if (!/^(file|data):/.test(r.url())) console.log("ASKED FOR", r.url()); });
  const go = async (h: string) => { await page.goto("about:blank"); await page.goto(`file:///tmp/tidy/design-${d}.html#size=${size}&${h}`); await page.waitForTimeout(250); };
  const shot = async (n: string) => { await page.locator("#win").screenshot({ path: `${out}/${d}-${size}-${n}.png` }); };
  const check = async (n: string) => { const bad = await page.evaluate(() => {
    const w = document.querySelector("#win")!.getBoundingClientRect(), said = new Set<string>();
    for (const e of document.querySelectorAll<HTMLElement>("#body button, #body [role=slider], #body input")) { const r = e.getBoundingClientRect(); if (!r.width) continue; const at = (e.getAttribute("aria-label") ?? e.innerText).slice(0, 30).replace(/\n/g, " "); if (r.width < 23.5 || r.height < 21.5) said.add(`small ${Math.round(r.width)}x${Math.round(r.height)} ${e.className} ${at}`); if ((r.right > w.right + 1 || r.bottom > w.bottom + 1) && !e.closest("[data-scroll]")) said.add(`outside ${e.className} ${at}`); if (!e.getAttribute("aria-label") && !e.innerText.trim() && !e.matches("input")) said.add(`no name ${e.className}`); }
    const top = document.querySelector(".top")!; if (top.scrollWidth > top.clientWidth) said.add(`top bar runs over by ${top.scrollWidth - top.clientWidth}`);
    for (const e of document.querySelectorAll<HTMLElement>("#body *")) if (e.childNodes.length && [...e.childNodes].some((c) => c.nodeType === 3 && c.textContent!.trim()) && parseFloat(getComputedStyle(e).fontSize) < 12) said.add("lettering under 12 " + e.className);
    return [...said].slice(0, 14); }); if (bad.length) console.log(d, size, n, bad.join(" | ")); };
  const step = async (n: string, f: () => Promise<unknown>) => { try { await f(); } catch (e) { console.log(d, size, n, "NOT POSSIBLE", String(e).split("\n").slice(0, 3).join(" ")); } await page.waitForTimeout(150); await shot(n); };
  for (const v of ["clips", "song", "sound"]) { await go(`view=${v}`); await shot(v); await check(v); }
  for (const v of ["clips", "song", "sound"]) { await go(`view=${v}&kind=empty`); await shot(`empty-${v}`); await check("empty " + v); }
  await go("view=clips&agents=1"); await check("agents"); await shot("clips-agents");
  for (const v of ["song", "clips", "sound"]) { await go(`view=${v}`); await step("master-from-" + v, async () => { await page.locator('[data-do="sel:main"]').first().click(); await page.waitForTimeout(100); const n = await page.locator('.devs[data-chain="main"] .dev:visible').count(); console.log(d, size, "Master pressed in", v, "-> boxes with knobs:", n); }); }
  for (const st of ["live", "unsaved", "stopped"]) { await go(`view=song&state=${st}`); await shot("state-" + st); await check("state " + st); }
  await go("view=clips"); await step("menu-clip", () => page.locator(".clip.on").first().click({ button: "right" }));
  await go("view=sound"); await step("menu-device", () => page.locator(".sound [data-box]").nth(1).click({ button: "right" }));
  await go("view=song"); await step("menu-track-keys", async () => { await page.locator('.song .tn').nth(1).focus(); await page.keyboard.press("Meta+Enter"); });
  await go("view=clips"); await step("recording", () => page.locator('[data-do="rec"]').click());
  await go("view=song"); await step("track-from-song", () => page.locator('[data-do^="sel:"]').nth(3).click());
  await go("view=clips&sel=dub"); await shot("clips-echo-chosen");
  await go("view=song"); await step("song-unfolded", () => page.evaluate(() => { const g = globalThis as any; (document.querySelectorAll("[data-do^=unfold]")[2] as HTMLElement).click(); }));
  await go("view=clips"); await step("catch", () => page.locator('[data-f="pop:catch"]').click());
  await go("view=clips"); await step("tip-auto", async () => { await page.locator('.ics [data-do="autoall"]').hover(); await page.waitForTimeout(450); });
  if (d === "a") await go("view=clips"); if (d === "a") await step("macros", () => page.locator('[data-f="pop:macros"]').first().click());
  await go("view=sound"); await step("macro-lines", async () => { await page.locator('[data-macro="1"]').first().hover(); await page.waitForTimeout(450); });
  await go("view=clips"); await step("listening", async () => { await page.locator(".find").fill("fe"); await page.locator('.it[data-drag^="sample"]').first().click(); await page.waitForTimeout(900); });
  const drag = async (item: string, to: () => Promise<{ x: number; y: number }>, name: string, view: string, drop = true) => { await go(`view=${view}`); await step(name, async () => { await page.locator(".find").fill(item); const a = (await page.locator(`.it[data-drag*=":${item}"]`).first().boundingBox())!; await page.mouse.move(a.x + 30, a.y + 10); await page.mouse.down(); await page.mouse.move(a.x + 60, a.y + 30, { steps: 3 }); const p = await to(); await page.mouse.move(p.x, p.y, { steps: 6 }); await page.mouse.move(p.x + 1, p.y); }); if (drop) await step(name + "-dropped", () => page.mouse.up()); };
  const mid = async (q: string, dx = 0.5, dy = 0.5) => { const b = (await page.locator(q).first().boundingBox())!; return { x: b.x + b.width * dx, y: b.y + b.height * dy }; };
  await drag("Echo", () => mid('[data-chain="main"] [data-box]:nth-child(3)', 0.9, 0.9), "drag-master", "clips");
  await drag("Reverb", () => mid('.clip[data-slot]', 0.5, 0.5), "drag-track", "clips");
  await drag("Dub throw", () => mid(".sound .urow:nth-child(4) [data-box]:nth-child(2)", 0.95, 0.5), "drag-between", "sound");
  await drag("Harbour", () => mid("[data-slot].empty"), "drag-sample", "clips");
  const sent = await page.locator(".kn.mini[role=slider]").count(); console.log(d, size, "send knobs", sent);
  await page.close();
}));
await browser.close();
