// The box under what the keyboard rests on, for hints that aren't in the bar at the bottom yet (#1867): it comes not after a
// click, and goes with Escape.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

test("a hint comes to the keyboard, not to a click, and goes with Escape", async () => {
  const { page, faults } = await gallery.own("view=Sound", (page) => page.clock.install());
  const hint = page.locator(".key-hint"), rest = async () => { await page.clock.runFor(1000); await settled(page); };
  const back = page.locator(".graph-rail .track-name").first(), words = (await back.getAttribute("title"))!;
  await back.focus();
  await rest();
  assert.equal(await hint.textContent(), words);
  assert.equal(await hint.isVisible(), true);
  const at = (await back.boundingBox())!, box = (await hint.boundingBox())!;
  assert.ok(box.y >= at.y + at.height, "under the name");
  assert.deepEqual(await problems(page), []);
  await back.focus();
  await rest();
  await page.keyboard.press("Escape");
  await rest();
  assert.equal(await hint.isVisible(), false, "Escape");
  await page.locator(".graph-rail .track-name").nth(1).click();
  await rest();
  assert.equal(await hint.isVisible(), false, "after a click");
  assert.deepEqual(faults, []);
});
