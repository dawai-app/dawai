// The four pictures for #435. Run it in app/: node <this file> <a folder for the pictures>
import { join } from "node:path";
import { pathToFileURL } from "node:url";
const { openGallery, settled } = await import(pathToFileURL(join(process.cwd(), "gallery/open.ts")).href), to = process.argv[2];
if (!to) throw new Error("say which folder the pictures go in");
const g = await openGallery();
try {
  const { page } = await g.open("view=Sound&pretend=unjoined"), shot = async (n) => { await settled(page); await page.screenshot({ path: join(to, `435-${n}.png`) }); console.log(n); };
  await page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Duck/ }).click(); await shot("bass-1440");
  await page.setViewportSize({ width: 1080, height: 900 }); await shot("left-1080");
  for (const [n, k] of [["halfway-1080", 0.5], ["right-1080", 1]]) { await page.locator(".sound.scrolls").evaluate((e, k) => { e.scrollLeft = (e.scrollWidth - e.clientWidth) * k; }, k); await shot(n); }
} finally { await g.close(); }
