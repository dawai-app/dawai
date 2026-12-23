// Pictures of the owner's window. Names after it: only those.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
const g = await openGallery(), out = "/work/shots/win", only = process.argv.slice(2);
const shot = async (name: string, address: string, then?: (page: any) => Promise<void>, width = 1080) => {
  if (only.length && !only.includes(name)) return;
  const w = [1080, 1440];
  try {
    const { page, faults } = await g.open(address);
    await page.setViewportSize({ width: 1080, height: 800 });
    await settled(page); await then?.(page);
    for (const width of w) { await page.setViewportSize({ width, height: 800 }); await settled(page); await page.screenshot({ path: `${out}/${name}-${width}.png` }); }
    if (faults.length) console.log(name, faults);
    await g.done(page);
  } catch (e) { console.log(name, String(e).slice(0, 400)); }
};
const wait = (text: string) => async (p: any) => { await p.getByText(text).first().waitFor({ timeout: 15000 }); };
const s = "view=Song&quit&pretend";
const mute = async (p: any) => { await p.getByRole("button", { name: /^Mute / }).first().click(); await p.waitForTimeout(200); };
await shot("song", s, mute);
await shot("clips", "view=Clips&quit&pretend", mute);
await shot("sound", "view=Sound&quit&pretend");
await shot("moving", s, async (p) => { const b = (await p.locator(".level .slot").nth(1).boundingBox())!; await p.mouse.move(b.x + b.width * 0.7, b.y + b.height / 2); await p.mouse.down(); await p.mouse.move(b.x + b.width * 0.5, b.y + b.height / 2, { steps: 4 }); });
await shot("opening", `${s}=never`, wait("Opening your song"));
await shot("away", `${s}=never`, wait("Can’t reach dawai"));
await shot("slow", `${s}=slow`, wait("taking longer"));
await shot("fault", `${s}=fault`, wait("because of a fault"));
await shot("other", `${s}=other`, wait("was updated"));
await shot("not-saved", s, async (p) => { await p.getByRole("button", { name: "Not saved" }).click(); });
await shot("cmd-s", s, async (p) => { await p.keyboard.press("Meta+s"); await p.locator(".notice").first().waitFor(); });
await shot("sounds", s, async (p) => { await p.getByRole("tab", { name: "Sounds" }).click(); });
await shot("master", s, async (p) => { await p.getByRole("tab", { name: "Master" }).click(); });
await g.close();
