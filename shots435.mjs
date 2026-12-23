import { openGallery, settled } from "/work/sound-rows/app/gallery/open.ts";
const g = await openGallery(), { page } = await g.open("view=Sound&pretend=unjoined"), shot = async (n) => { await settled(page); await page.screenshot({ path: `/work/try/435-${n}.png` }); };
await page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Duck/ }).click(); await shot("bass-1440");
await page.setViewportSize({ width: 1080, height: 900 }); await shot("left-1080");
for (const [n, k] of [["halfway-1080", 0.5], ["right-1080", 1]]) { await page.locator(".sound.scrolls").evaluate((e, k) => { e.scrollLeft = (e.scrollWidth - e.clientWidth) * k; }, k); await shot(n); }
const r = await g.open("view=Sound&pretend=recordings"); await r.page.getByRole("group", { name: "Vox: sound" }).getByRole("button", { name: "Cloud" }).click(); await settled(r.page); await r.page.screenshot({ path: "/work/try/424-recordings-1440.png" }).catch(() => {}); // only on #424's branch
await g.close();
