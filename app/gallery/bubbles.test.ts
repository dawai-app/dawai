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
