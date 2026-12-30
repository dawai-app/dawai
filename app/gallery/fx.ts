import { openGallery, settled } from "./open.ts";
const g = await openGallery(), out = "/work/fxshots/", W = { width: 1440, height: 900 }, S = { width: 1080, height: 720 };
const page = await (await g.browser.newContext({ viewport: W, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(8000);
page.on("pageerror", (e) => console.log("ERR", e.message.slice(0, 200)));
await page.addInitScript(() => { const idle = () => new Promise<void>((d) => requestAnimationFrame(() => requestIdleCallback(() => d(), { timeout: 3000 }))); Object.assign(window, { settled: async () => { await document.fonts.ready; await idle(); await idle(); } }); });
const only = process.argv[2];
for (const [name, ask, size, fold] of [
  ["song-full", "view=Song&open=bass&tab=sound", W, false], ["song-folded", "view=Song&open=bass&tab=sound", W, true],
  ["sound-full", "view=Sound", W, false], ["sound-folded", "view=Sound", W, true],
  ["small-full", "view=Song&open=bass&tab=sound", S, false], ["small-folded", "view=Song&open=bass&tab=sound", S, true],
  ["clips-full", "view=Clips&tab=sound", W, false],
  ["song-some", "view=Song&open=bass&tab=sound", W, "some"],
] as const) {
  if (only && !name.startsWith(only)) continue;
  try {
  await page.setViewportSize(size);
  await page.goto(`${g.url}?still&pretend=busytrack&selected=&${ask}`.replace("&selected=", "")); await page.locator("main").waitFor(); await settled(page); await page.waitForTimeout(600);
  if (fold) { await page.getByRole("button", { name: "Fold all" }).click(); if (fold === "some") for (const n of ["Filter", "Echo"]) await page.getByRole("button", { name: `Unfold ${n}` }).click(); await page.mouse.move(700, 5); await settled(page); await page.waitForTimeout(200); }
  await page.screenshot({ path: `${out}${name}.png` });
  console.log(name, JSON.stringify(await page.evaluate(() => [...document.querySelectorAll(".patch .node")].map((e) => { const r = e.getBoundingClientRect(); return `${e.querySelector("b")?.textContent} ${Math.round(r.width)}x${Math.round(r.height)}`; }))), JSON.stringify(await page.evaluate(() => { const l = document.querySelector(".lane.patch")!; return [l.clientWidth, l.clientHeight, l.scrollWidth, l.scrollHeight]; })));
  } catch (e) { console.log(name, String(e).slice(0, 300)); await page.screenshot({ path: `${out}${name}-bad.png` }); }
}
await g.close?.(); process.exit(0);
