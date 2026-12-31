// A level's or a pan's value, in the bubble at its handle. While it's hidden it isn't laid out at all: a bubble that's only
// unseen is placed against its handle again in every frame, for every level there is (#2127).
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

test("a hidden value bubble takes no part in the layout, and shows when its level is pointed at or has the keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound");
  const slot = page.locator(".level .slot:visible").first(), bubble = slot.locator(".bubble");
  const boxes = () => page.locator(".bubble").evaluateAll((all) => all.reduce((n, e) => n + e.getClientRects().length, 0));
  await slot.waitFor();
  assert.equal(await boxes(), 0);

  await slot.hover();
  await bubble.waitFor();
  assert.equal(await boxes(), 1);
  await page.mouse.move(0, 0);
  await bubble.waitFor({ state: "hidden" });

  await slot.focus();
  await page.keyboard.press("ArrowUp");
  await bubble.waitFor();
  await slot.blur();
  await settled(page);
  await bubble.waitFor({ state: "hidden" });
  assert.equal(await boxes(), 0);
  assert.deepEqual(faults, []);
});

test("in Clips a pan’s value stands under it, clear of Mute and Solo", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=mixing&layout=first");
  await page.locator(".clips .strip").first().waitFor();
  for (const size of [{ width: 1440, height: 900 }, { width: 1080, height: 600 }]) {
    await page.setViewportSize(size);
    await settled(page);
    // Where the open panel takes the mixer's room, it's shut first.
    if (await page.locator(".clips.gave").count()) await page.locator(".editor").getByRole("button", { name: "Hide" }).click();
    await settled(page);
    const strip = page.locator(".clips .strip").first(), pan = strip.locator(".amount .slot"), bubble = strip.locator(".amount .bubble");
    await pan.hover();
    await bubble.waitFor();
    const value = (await bubble.boundingBox())!, two = (await strip.locator(".two").boundingBox())!, at = (await pan.boundingBox())!;
    assert.ok(value.y >= at.y + at.height - 1 && value.y >= two.y + two.height && value.y + value.height <= size.height, `${size.width}: ${JSON.stringify({ value, two, at })}`);
    await page.mouse.move(0, 0);
    await bubble.waitFor({ state: "hidden" });
  }
  assert.deepEqual(faults, []);
});
