// Pictures for #303. Names after it: only those.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
const g = await openGallery(), out = "/work/shots/303", only = process.argv.slice(2);
const shot = async (name: string, address: string, then?: (page: any) => Promise<void>, width?: number) => {
  if (only.length && !only.includes(name)) return;
  try {
    const { page, faults } = await g.open(address);
    if (width) await page.setViewportSize({ width, height: 900 });
    await settled(page); await then?.(page); await settled(page);
    await page.screenshot({ path: `${out}/${name}.png` });
    if (faults.length) console.log(name, faults);
    await page.close();
  } catch (e) { console.log(name, String(e).slice(0, 400)); }
};
const wait = (text: string) => async (page: any) => { await page.getByText(text).first().waitFor({ timeout: 15000 }); };
const click = (name: string) => async (page: any) => { await page.getByRole("button", { name }).first().click(); };
for (const w of [1080, 1440]) await shot(`later-${w}`, "view=Song&pretend=later&agents=5", wait("You’ll hear Moss"), w);
await shot("open", "view=Song&pretend&open=bass");
await shot("clips", "view=Clips&pretend");
await shot("sound", "view=Sound&pretend");
await shot("not-saved", "view=Song&pretend=later&agents=5", async (p) => { await wait("You’ll hear Moss")(p); await click("Not saved")(p); });
await shot("not-heard", "view=Song&pretend=later&agents=5", async (p) => { await wait("You’ll hear Moss")(p); await click("Not heard yet")(p); });
await shot("lost", "view=Song&pretend=lost", wait("Reconnecting"));
await shot("stopped", "view=Song&pretend=stopped", wait("dawai has stopped"), 1080);
await shot("away", "view=Song&pretend=away", wait("Can’t reach dawai"), 1080);
await shot("starting", "view=Song&state=starting&unsaved&still", wait("Starting dawai again"));
await shot("other", "view=Song&pretend=other", wait("dawai was updated"));
const knob = async (p: any) => { const b = (await p.getByRole("slider", { name: "Energy" }).boundingBox())!; await p.mouse.move(b.x + b.width / 2, b.y + b.height / 2); await p.mouse.down(); await p.mouse.move(b.x + b.width / 2, b.y - 20, { steps: 4 }); await p.mouse.up(); };
await shot("refused", "view=Song&pretend=refuses", async (p) => { await knob(p); await wait("wasn’t changed")(p); });
await shot("refused-name", "view=Song&pretend=refuses", async (p) => { await p.getByRole("slider", { name: "Energy" }).click({ button: "right" }); await p.getByRole("menuitem", { name: "Rename" }).click(); await p.keyboard.type("Fire"); await p.keyboard.press("Enter"); await wait("Moss is changing")(p); });
await shot("broken", "view=Song&pretend=broken", async (p) => { await knob(p); await wait("connection broke")(p); });
await g.close();
