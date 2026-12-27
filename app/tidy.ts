import { chromium } from "playwright";
import { mkdirSync, existsSync, readdirSync, readFileSync } from "node:fs";
const out = process.env.SHOTS!; mkdirSync(out, { recursive: true });
const only = (process.env.ONLY ?? "a,b,c,d,e,f").split(",");
const browser = await chromium.launch();
const jobs = only.filter((d) => existsSync(`/tmp/tidy/design-${d}.html`)).flatMap((d) => ["large", "small"].flatMap((size) => [0, 1, 2, 3].map((part) => [d, size, part] as const)));
await Promise.all(jobs.map(async ([d, size, part]) => {
  const page = await browser.newPage({ viewport: { width: 1480, height: 960 } });
  page.setDefaultTimeout(4000);
  page.on("pageerror", (e) => console.log(d, size, "ERROR", e.message));
  page.on("request", (r) => { if (!/^(file|data):/.test(r.url())) console.log("ASKED FOR", r.url()); });
  const go = async (h: string) => { await page.goto("about:blank"); await page.goto(`file:///tmp/tidy/design-${d}.html#size=${size}&${h}`); await page.waitForTimeout(250); };
  const finder = async () => { if (!(await page.locator(".find").count())) await page.locator('[data-do="browser"], [data-do="side:browser"]').first().click(); };
  const shot = async (n: string) => { await page.locator("#win").screenshot({ path: `${out}/${d}-${size}-${n}.png` }); };
  const check = async (n: string) => { const bad = await page.evaluate(() => {
    const w = document.querySelector("#win")!.getBoundingClientRect(), said = new Set<string>();
    for (const e of document.querySelectorAll<HTMLElement>("#body button, #body [role=slider], #body input")) { const r = e.getBoundingClientRect(); if (!r.width) continue; const at = (e.getAttribute("aria-label") ?? e.innerText).slice(0, 30).replace(/\n/g, " "); if (r.width < 23.5 || r.height < 21.5) said.add(`small ${Math.round(r.width)}x${Math.round(r.height)} ${e.className} ${at}`); if ((r.right > w.right + 1 || r.bottom > w.bottom + 1) && !e.closest("[data-scroll]")) said.add(`outside ${e.className} ${at}`); if (!e.closest("[aria-hidden]") && !e.getAttribute("aria-label") && !e.innerText.trim() && !e.matches("input")) said.add(`no name ${e.className}`); }
    const top = document.querySelector(".top")!; if (top.scrollWidth > top.clientWidth) said.add(`top bar runs over by ${top.scrollWidth - top.clientWidth}`);
    for (const e of document.querySelectorAll<HTMLElement>("#body *")) if (e.childNodes.length && [...e.childNodes].some((c) => c.nodeType === 3 && c.textContent!.trim()) && parseFloat(getComputedStyle(e).fontSize) < 12) said.add("lettering under 12 " + e.className);
    return [...said].slice(0, 14); }); if (bad.length) console.log(d, size, n, bad.join(" | ")); };
  const step = async (n: string, f: () => Promise<unknown>) => { try { await f(); } catch (e) { console.log(d, size, n, "NOT POSSIBLE", String(e).split("\n").slice(0, 3).join(" ")); } await page.waitForTimeout(150); await shot(n); };
  const drag = async (item: string, to: () => Promise<{ x: number; y: number }>, name: string, view: string, drop = true) => { await go(`view=${view}`); await step(name, async () => { await finder(); await page.locator(".find").fill(item); const a = (await page.locator(`.it[data-drag*=":${item}"]`).first().boundingBox())!; await page.mouse.move(a.x + 30, a.y + 10); await page.mouse.down(); await page.mouse.move(a.x + 60, a.y + 30, { steps: 3 }); const p = await to(); await page.mouse.move(p.x, p.y, { steps: 6 }); await page.mouse.move(p.x + 1, p.y); }); if (drop) await step(name + "-dropped", () => page.mouse.up()); };
  const mid = async (q: string, dx = 0.5, dy = 0.5) => { const b = (await page.locator(q).first().boundingBox())!; return { x: b.x + b.width * dx, y: b.y + b.height * dy }; };
  if (part === 0) {
  for (const v of ["clips", "song", "sound"]) { await go(`view=${v}`); await shot(v); await check(v); }
  for (const v of ["clips", "song", "sound"]) { await go(`view=${v}&kind=empty`); await shot(`empty-${v}`); await check("empty " + v); }
  await go("view=clips&agents=1"); await check("agents"); await shot("clips-agents");
  for (const v of ["song", "clips", "sound"]) { await go(`view=${v}`); await step("master-from-" + v, async () => { await page.locator('[data-do="sel:main"]:visible, [data-do="into:main"]:visible').first().click(); await page.waitForTimeout(100); const n = await page.locator('.devs[data-chain="main"] .dev:visible, [data-graph="main"] .gn[data-box]:visible').count(); console.log(d, size, "Master pressed in", v, "-> boxes with knobs:", n); }); }
  }
  if (part === 1) {
  for (const st of ["live", "unsaved", "stopped"]) { await go(`view=song&state=${st}`); await shot("state-" + st); await check("state " + st); }
  await go("view=clips"); await step("menu-clip", () => page.locator(".clip.on").first().click({ button: "right" }));
  await go("view=sound"); await step("menu-device", () => page.locator(".graph [data-box] header").nth(1).click({ button: "right" }));
  await go("view=song"); await step("menu-track-keys", async () => { await page.locator('.song .tn, .list .tn').nth(1).focus(); await page.keyboard.press("Meta+Enter"); });
  await go("view=clips"); await step("recording", () => page.locator('[data-do="rec"]').click());
  await go("view=song"); await step("track-from-song", () => page.locator('[data-do^="sel:"]').nth(3).click());
  await go("view=clips&sel=dub"); await shot("clips-echo-chosen");
  if (d !== "d") await go("view=song"); if (d !== "d") await step("song-unfolded", () => page.evaluate(() => { const g = globalThis as any; (document.querySelectorAll("[data-do^=unfold]")[2] as HTMLElement).click(); }));
  await go("view=clips"); await step("catch", () => page.locator('[data-f="pop:catch"]').click());
  await go("view=clips"); await step("tip-auto", async () => { await page.locator('.ics [data-do="autoall"]').hover(); await page.waitForTimeout(450); });
  }
  if (part === 2) {
  await go("view=sound"); await step("whole-song", () => page.locator('[data-do="show:Whole song"]').click()); await check("whole-song");
  await step("whole-hover", () => page.locator('.whole [data-track="dub"]').hover());
  await step("into-from-whole", () => page.locator('.whole [data-do^="into:"]').nth(4).click());
  await go("view=sound&z=0.6"); await shot("graph-60");
  await go("view=sound&sel=dub"); await shot("graph-dub");
  await go("view=sound&z=1"); await step("group", async () => { await page.locator(".graph .gn[data-box] .grip", { hasText: "Compressor" }).last().click(); await page.locator('[data-do="group"]').click(); });
  await step("knob", () => page.locator('[data-do^="rackknob"]').last().click());
  await step("mapped", async () => { await page.locator(".rkf").last().waitFor(); await page.locator('.gn[aria-label="Compressor"] [role=slider]').last().scrollIntoViewIfNeeded(); const q = (await page.locator('.gn[aria-label="Compressor"] [role=slider]').last().boundingBox())!; await page.mouse.click(q.x + 20, q.y + 20); });
  await step("folded", async () => { await page.locator('[data-do="mapdone"]').click(); await page.locator('.rkf .ib.tiny').first().click(); });
  await step("menu-rack", () => page.locator('.gn.rk header, .gn.rkf header').first().click({ button: "right" })); await step("saved", () => page.locator('#pop button', { hasText: "Save to browser" }).click());
  await step("menu-rackknob", () => page.locator('.rk .gk .kn').first().click({ button: "right" }));
  await go("view=sound&z=1"); await step("group-notes", async () => { await page.locator(".graph .grip", { hasText: "Saw" }).first().click(); await page.keyboard.press("Meta+g"); });
  await go("view=sound&z=1"); await step("cable-pull", async () => { const n = page.locator('[aria-label="LFO"]').first(); await n.hover(); const a = (await n.locator(".port").boundingBox())!, b = (await page.locator('.graph [aria-label="Saw"] [role=slider]').first().boundingBox())!; await page.mouse.move(a.x + 12, a.y + 12); await page.mouse.down(); await page.mouse.move(b.x + 20, b.y + 20, { steps: 8 }); }); await step("cable-done", () => page.mouse.up());
  await go("view=sound&z=1"); await step("box-moves", async () => { const h = (await page.locator('.graph [aria-label="Compressor"] header').first().boundingBox())!, b = (await page.locator('.graph [aria-label="Drive"]').first().boundingBox())!; await page.mouse.move(h.x + 20, h.y + 8); await page.mouse.down(); await page.mouse.move(b.x + b.width + 8, b.y + 30, { steps: 8 }); }); await step("box-moved", () => page.mouse.up());
  }
  if (part === 3) {
  if (d === "f") {
    for (const v of ["song", "sound"]) { await go(`view=${v}`); await step("mixer-in-" + v, () => page.locator('[data-f="fopen:mixer"]').first().click()); await check("mixer in " + v); }
    await step("mixer-other-track", () => page.locator('.mcols [data-do="sel:dub"]').click());
    await go("view=song"); await step("pins", () => page.locator('[data-f="pins"]').click()); await check("pins");
    await go("view=clips"); await step("clips-point", () => page.locator('.cols .col[data-track]').nth(3).hover());
    await go("view=clips"); const was = await page.locator(".low.shut").count(); await step("clips-flip", () => page.locator('[data-f="fopen:track"]').first().click()); await check("clips flipped"); console.log(d, size, "panel shut before and after", was, await page.locator(".low.shut").count());
    for (const tab of ["Notes", "Automation", "Stutter"]) { await go("view=song"); await step("tab-" + tab, async () => { await page.locator('[data-f="fopen:track"]').first().click(); await page.locator(`[data-f="tab:${tab}"]`).click(); }); await check("tab " + tab); }
    await go("view=song"); await step("keys", async () => { await page.locator('.song .tn').nth(4).focus(); await page.keyboard.press("Enter"); const a = await page.locator(".low:not(.shut)").count(); await page.keyboard.press("Escape"); console.log(d, size, "opened by keys", a, "shut by Escape", await page.locator(".low.shut").count(), "focus", await page.evaluate(() => (document.activeElement as HTMLElement)?.dataset.f)); });
    await go("view=sound"); await step("menu-add-knob", async () => { await page.locator('.gn.rkf header').first().click({ button: "right" }); await page.locator("#pop button", { hasText: "Add a knob" }).click(); console.log(d, size, "menu shut", await page.locator("#pop").isHidden(), "mapping", await page.locator(".mapping").count()); });
    await go("view=clips"); await step("focus-seen", async () => { await page.locator('.cols [data-do^="sel:"]').nth(9).focus(); for (let i = 0; i < 90; i++) await page.keyboard.press("Shift+Tab"); const r = await page.evaluate(() => { const e = document.activeElement!, c = e.closest(".cols"), s = document.querySelector(".rowsc")!.getBoundingClientRect(); return c && !e.closest(".rowsc") ? [Math.round(e.getBoundingClientRect().left), Math.round(s.right)] : "outside"; }); console.log(d, size, "focused control's left, scene column's right", JSON.stringify(r)); });
    await go("view=clips"); await step("both-panels", async () => { if (!(await page.locator(".find").count())) await page.locator('[data-do="browser"]').click(); await page.locator('[data-do="agents"]').click(); }); await check("both panels");
  }
  await go("view=sound"); await step("macro-lines", async () => { if (!(await page.locator('[data-macro="1"]').count())) await page.locator('[data-f="pop:pins"], [data-f="pins"]').first().click(); await page.locator('[data-macro="1"]').first().hover(); await page.waitForTimeout(450); });
  await go("view=clips"); await step("listening", async () => { await finder(); await page.locator(".find").fill("fe"); await page.locator('.it[data-drag^="sample"]').first().click(); await page.waitForTimeout(900); });
  await drag("Echo", () => mid('[data-chain="main"] [data-box]:nth-child(3)', 0.9, 0.9), "drag-master", "clips");
  await drag("Reverb", () => mid('.clip[data-slot]', 0.5, 0.5), "drag-track", "clips");
  await drag("Dub throw", () => mid('.graph .gn[data-box]', 1.05, 0.5), "drag-between", "sound");
  await drag("Harbour", () => mid("[data-slot].empty"), "drag-sample", "clips");
  const sent = await page.locator(".kn.mini[role=slider]").count(); console.log(d, size, "send knobs", sent); }
  await page.close();
}));
// The same pictures four to a sheet, to look through quickly.
const files = readdirSync(out).filter((f) => f.endsWith(".png")).sort(), sheets: [string, string[]][] = [];
for (const d of only) for (const size of ["large", "small"]) { const l = files.filter((f) => f.startsWith(`${d}-${size}-`)), n = size === "large" ? 4 : 6; for (let i = 0; i < l.length; i += n) sheets.push([`sheet-${d}-${size}-${String(i / n + 1).padStart(2, "0")}.png`, l.slice(i, i + n)]); }
await Promise.all([0, 1, 2, 3].map(async (k) => { const page = await browser.newPage({ viewport: { width: 2000, height: 1200 } }); for (const [name, l] of sheets.filter((_, i) => i % 4 === k)) { await page.setContent(`<body style="margin:0;background:#555;display:grid;grid-template-columns:1fr 1fr;gap:6px;font:16px sans-serif;color:#fff">${l.map((f) => `<div>${f}<img style="width:100%;display:block" src="data:image/png;base64,${readFileSync(out + "/" + f).toString("base64")}"></div>`).join("")}`); await page.screenshot({ path: `${out}/${name}`, fullPage: true }); } }));
await browser.close();
