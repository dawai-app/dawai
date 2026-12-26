import { readFileSync } from "node:fs";
import { openGallery, settled } from "./open.ts";
const gallery = await openGallery();
const shot = async (page: any, name: string) => { await settled(page); await page.screenshot({ path: `/tmp/${name}.png` }); console.log(`PICTURE ${name} ${readFileSync(`/tmp/${name}.png`).toString("base64")}`); };
const { page } = await gallery.open("view=Song&pretend=busy");
await page.setViewportSize({ width: 1080, height: 700 });
await page.locator(".notice", { hasText: "keep up" }).waitFor();
await shot(page, "nearly");
await page.evaluate(() => {
  const { pretend: p, dawai } = window as any, ids = dawai.known().music.tracks.slice(0, 3).map((t: any) => t.id);
  ["Warm analogue pads with a long tail", "Bass that follows the kick drum closely", "Drums recorded in the big hall upstairs"].forEach((now, i) => ids[i] && p.by("a2", { set: ids[i], field: "name", now }));
  p.say({ is: "busy", busy: { how: "breaking", tracks: ids.length > 2 ? ids : [...ids, "main"] } });
});
await page.locator(".notice", { hasText: "breaking up" }).waitFor();
await shot(page, "breaking-long");
await page.evaluate(() => { const { pretend: p } = window as any; p.say({ is: "busy", busy: null }); p.say({ is: "busy", busy: { how: "not_the_song", tracks: [] } }); });
await page.locator(".notice", { hasText: "headphones" }).waitFor();
await shot(page, "not-the-song");
await page.evaluate(() => {
  const { pretend: p } = window as any; p.say({ is: "busy", busy: null });
  p.aboutFile = { is: "no", why: "memory", wrong: "Long rain needs 350 MB, and there's room for 120 MB more. Recordings can take 4 GB on this Mac", fix: "Use a shorter file" };
  const data = new DataTransfer(); data.items.add(new File(["sound"], "Long rain.wav"));
  document.querySelector('section[aria-label="Bass"] .lane-of, section .lane-of')!.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: data }));
});
await page.locator(".arriving [role=alert], .arriving").first().waitFor();
await page.getByText("Use a shorter file").waitFor();
await shot(page, "no-memory");
process.exit(0);
