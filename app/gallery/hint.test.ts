// A button's hint for the keyboard: it comes once the keyboard rests on it, not after a click, and goes with Escape.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend } from "./pretending.ts";

const gallery = theGallery();

test("a hint comes to the keyboard, not to a click, and goes with Escape", async () => {
  const { page, faults } = await gallery.own("view=Song&state=away", (page) => page.clock.install());
  const hint = page.locator(".key-hint"), rest = async () => { await page.clock.runFor(1000); await settled(page); };
  const back = page.getByRole("button", { name: "Back to the song" }), words = (await back.getAttribute("title"))!;
  await back.click();
  await rest();
  assert.equal(await hint.isVisible(), false, "after a click");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await rest();
  assert.equal(await hint.textContent(), words);
  assert.equal(await hint.isVisible(), true);
  const at = (await back.boundingBox())!, box = (await hint.boundingBox())!;
  assert.ok(box.y >= at.y + at.height, "under the button");
  assert.deepEqual(await problems(page), []);
  await back.focus();
  await rest();
  await page.keyboard.press("Escape");
  await rest();
  assert.equal(await hint.isVisible(), false, "Escape");
  assert.deepEqual(faults, []);
});

test("something that's off says why", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), keep = page.getByRole("button", { name: "Keep what I’m hearing" });
  await keep.waitFor();
  await pretend(page, (p) => { p.takes = p.takes.filter((t) => t !== "keep"); p.cut(); });
  await page.locator('[data-cannot][aria-label="Keep what I’m hearing"]').focus();
  await page.locator(".key-hint").filter({ hasText: "dawai can’t do this yet." }).waitFor();
  assert.deepEqual(faults, []);
});
