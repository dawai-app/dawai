// The Ramp box in a window too short for it and the big knobs, and what "to" is filled with.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();

/** Energy and two more, as First song has three big knobs. */
const three = async (page: Page) => {
  await page.locator(".bigs .macro").first().waitFor();
  await page.evaluate(() => ["Dirt", "Space"].forEach((name, i) => (window as unknown as Its).pretend.by("a2", { make: { id: `?${name}`, kind: "node", in: "song", is: "macro", name, on: true, order: 10 + i } } as never)));
  await page.locator(".bigs .macro").nth(2).waitFor();
  await settled(page);
};

test("at the smallest window the box folds to a button, and it and a knob's menu open it", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await three(page);
  const box = page.getByRole("textbox", { name: "to" }), fold = page.getByRole("button", { name: "Ramp…", exact: true });
  const inTo = () => page.waitForFunction(() => document.activeElement === document.querySelector(".ramp-box input"));
  const third = page.locator(".bigs [role=slider]").nth(2);
  const thirdSeen = () => page.locator(".bigs").evaluate((e) => { const all = e.querySelectorAll("[role=slider]"), k = all[2]!.getBoundingClientRect(), b = e.getBoundingClientRect(); return k.top >= b.top && k.bottom <= b.bottom; });
  assert.equal(await box.isVisible(), true, "a tall window has the box");
  await page.setViewportSize({ width: 1080, height: 720 });
  await fold.waitFor();
  assert.equal(await box.isVisible(), false);
  // With "Record moves" under them the knobs scroll here, and the keyboard brings the last one into sight.
  await third.focus();
  assert.equal(await thirdSeen(), true);
  await page.locator(".bigs").evaluate((e) => { e.scrollTop = 0; });
  assert.deepEqual(await problems(page), []);
  await fold.press("Enter");
  await inTo();
  assert.equal(await fold.count(), 0);
  // Folded again, once the window has been tall.
  await page.locator(".bigs [role=slider]").first().focus();
  await page.setViewportSize({ width: 1440, height: 900 });
  await settled(page);
  await page.setViewportSize({ width: 1080, height: 720 });
  await fold.waitFor();
  await page.locator(".bigs [role=slider]").first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Ramp…" }).click();
  await inTo();
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("a window that gets short leaves the box open while the keyboard is in it", async () => {
  const { page } = await gallery.open("view=Song&pretend=");
  await three(page);
  await page.getByRole("textbox", { name: "to" }).focus();
  await page.setViewportSize({ width: 1080, height: 720 });
  await settled(page);
  assert.equal(await page.locator(".ramp-fold").count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector(".ramp-box input")), true);
  await gallery.done(page);
});

test("\"to\" is 90 for a macro, and where it is now for another percent setting", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=");
  const to = page.getByRole("textbox", { name: "to" });
  await page.getByRole("slider", { name: /pan/i }).first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Ramp…" }).click();
  await page.waitForFunction(() => document.activeElement === document.querySelector(".ramp-box input"));
  assert.equal(await to.inputValue(), "0");
  // Enter straight away moves nothing.
  await to.press("Enter");
  await page.locator(".ramp-box .problem").getByText(/is already at/).waitFor();
  await page.getByRole("combobox", { name: "What to ramp" }).selectOption("Energy");
  assert.equal(await to.inputValue(), "90");
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
