// #358: makes the connection break while the check goes through the page, by slowing the browser. `old`: looks at once, as the test did. `new`: waits for the state first.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
import { problems } from "/work/dawai/app/look/check-screen.ts";
const g = await openGallery(), SAYS = "Reconnecting to the sound…";
const once = async (how: string, rate: number) => {
  const { page } = await g.open("view=Song&state=usual"), dev = await page.context().newCDPSession(page);
  page.setDefaultTimeout(20_000);
  await dev.send("Emulation.setCPUThrottlingRate", { rate });
  await page.goto(`${g.url}?still&view=Song&pretend=lost`);
  await page.locator("main").waitFor();
  await settled(page);
  if (how === "new") { await page.getByText(SAYS, { exact: true }).waitFor(); await settled(page); }
  const before = await page.getByText(SAYS).count(), t = Date.now(), all = await problems(page), after = await page.getByText(SAYS).count();
  console.log(`${how} ×${rate}: ${all.length} problems in ${Date.now() - t} ms, lost ${before} → ${after}. ${all.slice(0, 2).join(" | ").slice(0, 330)}`);
  await dev.send("Emulation.setCPUThrottlingRate", { rate: 1 });
  await g.done(page);
};
for (const how of ["old", "new"]) for (const rate of [1, 2, 4, 8]) try { await once(how, rate); await once(how, rate); } catch (e) { console.log(how, rate, String(e).slice(0, 200)); }
await g.close();
