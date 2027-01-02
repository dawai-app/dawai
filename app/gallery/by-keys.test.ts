// The white edge of the keyboard's place: only once Tab or an arrow key has moved it there, until the mouse is pressed.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { theGallery } from "./open.ts";

const gallery = theGallery();
/** Whether the browser would mark what has the keyboard, and the edge that's drawn round it. */
const at = (page: Page) => page.evaluate(() => {
  const e = document.activeElement!, s = getComputedStyle(e);
  return [e.matches(":focus-visible"), s.outlineStyle === "none" ? "none" : `${s.outlineStyle} ${s.outlineWidth}`];
});

test("dragging the panel's edge and then Space shows no white edge, Tab does, and a click takes it away", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass");
  const edge = page.locator("div.edge"), box = (await edge.boundingBox())!;
  await page.mouse.move(box.x + 300, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 300, box.y - 40);
  await page.mouse.up();
  await edge.and(page.locator(":focus")).waitFor();
  await page.keyboard.press("Space");
  assert.deepEqual(await at(page), [true, "none"], "the browser would have drawn it");
  await page.keyboard.press("Tab");
  assert.deepEqual(await at(page), [true, "solid 2px"]);
  await page.keyboard.press("Shift+Tab");
  await edge.and(page.locator(":focus")).waitFor();
  assert.deepEqual(await at(page), [true, "solid 2px"]);
  await edge.click({ position: { x: 300, y: 3 } });
  assert.equal((await at(page))[1], "none");
  assert.deepEqual(faults, []);
});

test("a panel opened by a shortcut has no edge until an arrow key goes to another line", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await page.keyboard.press("Meta+o");
  const inside = page.getByRole("dialog", { name: "Song", exact: true }).locator("[data-item]:focus");
  await inside.waitFor();
  assert.equal((await at(page))[1], "none");
  const first = await inside.elementHandle();
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction((was) => document.activeElement !== was, first);
  assert.equal((await at(page))[1], "solid 2px");
  assert.deepEqual(faults, []);
});
