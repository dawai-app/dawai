// Shift M: one key to Master's devices, and Shift M again or Escape back to where the keyboard was.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
/** Waits until the keyboard is there. */
const has = (page: Page, at: Locator) => at.and(page.locator(":focus")).waitFor();
/** Master's first device, in the panel below or in Sound. */
const first = (page: Page) => page.locator('[data-graph="main"] .chain [data-box-id] [data-item]').first();
const name = (page: Page, track: string) => page.locator(`[data-track-name="${track}"]`).first();
const panel = (page: Page) => page.locator(".editor");

test("in Song it opens Master below, and goes back to a shut panel and the same place, by Shift M and by Escape", async () => {
  const { page, faults } = await gallery.open("view=Song");
  await name(page, "bass").focus();
  for (const goes of ["Shift+M", "Escape"]) {
    await page.keyboard.press("Shift+M");
    await has(page, first(page));
    await clean(page, "Master below");
    await page.keyboard.press(goes);
    await has(page, name(page, "bass"));
    assert.equal(await panel(page).count(), 0, `${goes} shuts it again`);
  }
  // Capital M by the Mac's menu does the same.
  const menu = () => page.evaluate(() => !window.dispatchEvent(new Event("dawai-master", { cancelable: true })));
  assert.equal(await menu(), true);
  await has(page, first(page));
  assert.equal(await menu(), true);
  await has(page, name(page, "bass"));
  assert.deepEqual(faults, []);
});

test("it goes back into another track's tab, and leaves alone what the person opened since", async () => {
  const { page, faults } = await gallery.open("view=Song");
  await name(page, "bass").click();
  const notes = panel(page).locator(".notes .rows");
  await notes.focus();
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await page.keyboard.press("Escape");
  await has(page, notes);
  assert.equal(await panel(page).getByRole("tab", { name: "Notes" }).getAttribute("aria-selected"), "true");

  // Another track since: Escape there only shuts the panel, and Shift M goes afresh, back to that track.
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await name(page, "kick").click();
  await panel(page).and(page.getByRole("region", { name: "Kick editor" })).waitFor();
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await page.keyboard.press("Shift+M");
  await has(page, name(page, "kick"));
  await page.getByRole("region", { name: "Kick editor" }).waitFor();
  assert.deepEqual(faults, []);
});

test("it puts the mixer back", async () => {
  const { page, faults } = await gallery.open("view=Song");
  await name(page, "bass").focus();
  await page.keyboard.press("x");
  const mixer = page.locator(".mx-panel");
  await mixer.waitFor();
  const level = mixer.getByRole("slider", { name: "Bass level" });
  await level.focus();
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await page.keyboard.press("Shift+M");
  await has(page, level);
  assert.equal(await mixer.count(), 1);
  assert.deepEqual(faults, []);
});

test("Escape shuts what's open on top first", async () => {
  const { page, faults } = await gallery.open("view=Song");
  await name(page, "bass").focus();
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await page.keyboard.press("Meta+Enter");
  const menu = page.getByRole("menu");
  await menu.waitFor();
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  await has(page, first(page));
  await page.keyboard.press("Enter"); // everything the device has
  const box = panel(page).locator(".box-panel");
  await box.waitFor();
  await page.keyboard.press("Escape");
  await box.waitFor({ state: "detached" });
  assert.equal(await panel(page).count(), 1, "still on Master");
  await page.keyboard.press("Escape");
  await has(page, name(page, "bass"));

  assert.deepEqual(faults, []);
});

test("in a text box Shift M writes an M", async () => {
  // Only the window on a program has a search field.
  const { page, faults } = await gallery.open("view=Song&pretend");
  await page.locator(".master-row").waitFor();
  await page.keyboard.press("/");
  const search = page.getByRole("searchbox", { name: "Search everything" }).or(page.getByRole("textbox", { name: "Search everything" }));
  await has(page, search);
  await page.keyboard.press("Shift+M");
  assert.equal(await search.inputValue(), "M");
  assert.equal(await panel(page).count(), 0);
  assert.deepEqual(faults, []);
});

test("in Clips it's the panel below, and in Sound it's Master's graph", async () => {
  const { page, faults } = await gallery.open("view=Clips");
  const clip = page.getByRole("button", { name: /^Rolling/ });
  await clip.focus();
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await clean(page, "Clips");
  await page.keyboard.press("Escape");
  await has(page, clip);

  await page.keyboard.press("3");
  const bass = page.locator('.graph-rail [data-track-name="bass"]');
  await bass.click();
  await has(page, bass);
  for (const goes of ["Shift+M", "Escape"]) {
    await page.keyboard.press("Shift+M");
    await has(page, first(page));
    await clean(page, "Sound");
    await page.keyboard.press(goes);
    await has(page, bass);
    assert.equal(await bass.getAttribute("aria-pressed"), "true");
  }
  // From the whole song too, and back to it, with the keyboard on the same card's button.
  const whole = page.getByRole("tab", { name: "Whole song" });
  await whole.click();
  const inCard = page.locator(".graph-main").getByRole("button", { name: "Perc: Backbeat" }).first();
  await inCard.focus();
  await page.keyboard.press("Shift+M");
  await has(page, first(page));
  await page.keyboard.press("Escape");
  await has(page, inCard);
  assert.equal(await whole.getAttribute("aria-selected"), "true");
  assert.deepEqual(faults, []);
});
