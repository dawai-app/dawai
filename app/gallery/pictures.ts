// Makes the pictures in plan/look/. Run `npm run pictures` in app/ after changing how something looks.
import { fileURLToPath } from "node:url";
import { openGallery } from "./open.ts";

const folder = fileURLToPath(new URL("../../plan/look/", import.meta.url));
const pictures = {
  "colour-and-buttons": ["Colour", "Buttons, choices and fields"],
  "knobs-and-levels": ["Knobs", "Levels, amounts and readings"],
  "clips-and-nodes": ["Clips", "Samples and settings"],
  "shapes-and-lines": ["Shapes and slices", "Lines with controls"],
  "lists-and-messages": ["Who", "Empty, loading and failed"],
};

const gallery = await openGallery();
const page = await gallery.browser.newPage({ viewport: { width: 1320, height: 900 }, reducedMotion: "reduce" });
await page.goto(gallery.url + "?still");
await page.addStyleTag({ content: "html, body, #root { height: auto !important; overflow: visible !important }" }); // the whole page, not a window of it
await page.waitForTimeout(400);
for (const [name, [first, last]] of Object.entries(pictures)) {
  const box = (section: string) => page.locator("section", { has: page.getByRole("heading", { name: section, exact: true, level: 2 }) }).first().boundingBox();
  const [a, b] = [(await box(first!))!, (await box(last!))!];
  await page.screenshot({ path: `${folder}${name}.png`, fullPage: true, clip: { x: 0, y: a.y, width: 1320, height: b.y + b.height - a.y + 16 } });
}
// The three views, as a window of an ordinary size.
await page.setViewportSize({ width: 1440, height: 900 });
for (const [name, ask] of Object.entries({ song: "view=Song", clips: "view=Clips&state=live&said=kept", sound: "view=Sound&tab=Sound", "track-open": "view=Song&open=bass", "sound-stopped": "view=Sound&state=stopped" })) {
  await page.goto(`${gallery.url}?still&${ask}`);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${folder}${name}.png` });
}
// A patch, with room for all of it.
await page.goto(`${gallery.url}?still&patch`);
await page.addStyleTag({ content: ".patch-page { width: 1400px !important; height: 620px !important; margin-block: 20px !important }" });
await page.waitForTimeout(400);
await page.locator(".board").screenshot({ path: `${folder}patch.png` });
// Halfway through connecting its LFO to a knob.
await page.locator("[data-place=lfo] .node > button").first().hover();
for (const [i, at] of ["[data-place=lfo] > [data-out]", "[data-place=filter] [aria-label=Resonance]"].entries()) {
  const r = (await page.locator(at).boundingBox())!;
  await page.mouse.move(r.x + r.width / 2, r.y + r.height / 2, { steps: 4 });
  if (!i) await page.mouse.down();
}
await page.waitForTimeout(200);
await page.locator(".board").screenshot({ path: `${folder}connecting.png` });
await gallery.close();
