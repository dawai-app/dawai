// Racks saved for every song, in the browser, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { racked } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = racked();
const row = (page: Page, saved: number) => page.locator(`#sound-rack-${saved}`);
const racksTab = (page: Page) => page.locator(".sounds").getByRole("radio", { name: "Racks", exact: true });
/** It may be shut, as in a window that someone has used. */
const showBrowser = async (page: Page) => { if (!(await page.locator(".sounds").count())) await page.getByRole("button", { name: "Browser", exact: true }).click(); };
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is));
const headings = (page: Page) => page.locator(".sounds .list > .day").allInnerTexts();

test("Save to browser in a rack's menu says what was saved, and Show it opens the browser there", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=savedracks");
  await page.locator(`section[data-rack][data-box-id="${ids.growl}"] .rack-name`).click({ button: "right" });
  await pretend(page, (p) => { p.savedWithout = [{ is: "sidechain", name: "Kick" }]; });
  await page.getByRole("menuitem", { name: "Save to browser" }).click();
  // Growl is there already, so it's saved beside it.
  await says(page, "Saved as Growl 2, without its sidechain from Kick. Growl was there already.");
  assert.ok((await asked(page)).includes("save_rack"));
  await page.locator(".notice").getByRole("button", { name: "Show it" }).click();
  await row(page, 10).waitFor();
  await page.waitForFunction(() => document.activeElement?.id === "sound-rack-10");
  assert.equal(await racksTab(page).getAttribute("aria-checked"), "true");
  assert.equal(await row(page, 10).locator("[data-chosen]").count(), 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("under Racks each is under its kind, by name, and a search finds one by what's inside", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=savedracks");
  await showBrowser(page);
  await racksTab(page).click();
  await row(page, 3).waitFor();
  assert.deepEqual(await headings(page), ["Instruments", "Effects", "Can’t be used"]);
  assert.match(await row(page, 4).innerText(), /Wide echo\s*Delay, Width.*by Moss/s);
  assert.match(await row(page, 8).innerText(), /Needs a newer dawai/);
  assert.match(await row(page, 9).innerText(), /Can’t be read/);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("searchbox", { name: "Search sounds" }).fill("lfo");
  await row(page, 5).filter({ hasText: "Effect rack · LFO, Speed" }).waitFor();
  assert.equal(await row(page, 3).count(), 0);
  await page.getByRole("searchbox", { name: "Search sounds" }).fill("");
  await pretend(page, (p) => p.racksSaved([]));
  await page.getByRole("heading", { name: "Right-click a rack to save it here." }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("while dawai doesn't show saved racks, the browser has no Racks", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await showBrowser(page);
  await page.locator(".sounds").getByRole("radio", { name: "Effects", exact: true }).waitFor();
  assert.equal(await racksTab(page).count(), 0);
  assert.deepEqual(faults, []);
});

test("Remove takes it out at once, and Undo in the notice puts it back", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=savedracks");
  await showBrowser(page);
  await racksTab(page).click();
  await row(page, 4).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await says(page, "Removed Wide echo from the browser.");
  await answered(page);
  assert.equal(await row(page, 4).count(), 0);
  // Before `problems`, which closes a notice.
  await page.locator(".notice").getByRole("button", { name: "Undo" }).click();
  await row(page, 4).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual((await asked(page)).filter((is) => is.endsWith("_rack")), ["remove_rack", "bring_back_rack"]);
  // A refusal stands under the row.
  await pretend(page, (p) => { p.refusal = { wrong: "The disk is full", fix: "Make room" }; });
  await row(page, 3).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await row(page, 3).locator(".refusal", { hasText: "The disk is full. Make room." }).waitFor();
  assert.equal(await row(page, 3).count(), 1);
  assert.deepEqual(faults, []);
});
