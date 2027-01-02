// "Matching level…" on the browser's row while "Use" takes longer than half a second, on the window with a program that stands
// in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, fold, half, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const row = (page: Page, name: string) => page.locator(".sounds li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const said = (page: Page) => page.locator(".sounds").getByText("Matching level…");
const gone = (page: Page) => said(page).waitFor({ state: "detached" });
const edits = (page: Page) => pretend(page, (p) => p.heard.filter((m) => m.is === "edit").length);
type Timed = { pressed: number; after?: number };
/** How long after the last press it was first said, if it was, as the page saw it: a busy computer can't get that wrong. */
const after = (page: Page) => page.evaluate(() => (window as unknown as Timed).after);

async function open(scene = "", width = 1440) {
  const it = await gallery.own(`view=Song&pretend=${scene}`), { page } = it;
  await page.setViewportSize({ width, height: 900 });
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await page.evaluate(() => {
    const w = window as unknown as Timed;
    const press = () => { w.pressed = performance.now(); w.after = undefined; };
    addEventListener("click", press, true);
    addEventListener("pointerup", press, true);
    new MutationObserver(() => { if (w.after === undefined && document.querySelector(".sounds .matching")) w.after = performance.now() - w.pressed; }).observe(document.body, { childList: true, subtree: true, attributes: true, characterData: true }); // React reuses the row's words
  });
  return it;
}
const holds = (page: Page) => pretend(page, (p) => { p.holding = true; });
const answer = (page: Page) => page.evaluate(() => { const p = (window as unknown as Its).pretend; p.holding = false; p.answer(); });
/** All of it is shown: nothing of it is cut off by its own box or the row's. */
const whole = async (page: Page) => assert.ok(await said(page).evaluate((e) => e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().right <= e.parentElement!.getBoundingClientRect().right + 1), "it's whole");
const use = async (page: Page, name: string) => {
  await row(page, name).locator(".name").click();
  await row(page, name).getByRole("button", { name: `Use ${name} on Bass` }).click();
};

test("a quick “Use” says nothing, and a long one says it after half a second until the sound is in", async () => {
  const { page, faults } = await open();
  await use(page, "Saw");
  await answered(page);
  await page.waitForTimeout(800); // past the half second, to see that nothing comes
  assert.equal(await after(page), undefined);

  await holds(page);
  const before = await edits(page);
  await use(page, "Tone");
  await said(page).waitFor();
  assert.ok((await after(page))! >= 500, `said after ${await after(page)} ms`);
  assert.equal(await row(page, "Tone").locator(".matching").count(), 1, "on the row that was pressed");
  await whole(page);
  // Again does nothing more, and everything else goes on working.
  await row(page, "Tone").getByRole("button", { name: "Use Tone on Bass" }).click();
  assert.equal(await edits(page), before + 1);
  await row(page, "Saw").locator(".name").click();
  assert.equal(await said(page).count(), 1);
  // Shut and opened again, the browser still knows.
  const browser = page.getByRole("button", { name: "Browser", exact: true });
  await browser.click();
  await browser.click();
  await said(page).waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await answer(page);
  await gone(page);
  assert.deepEqual(faults, []);
});

test("it goes when the sound is refused, and it's said for one from the menu in a narrow window", async () => {
  const { page, faults } = await open("", 1080);
  await holds(page);
  await pretend(page, (p) => { p.refusal = { wrong: "That sound can't go there." }; });
  await row(page, "Tone").locator(".name").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Use on Bass" }).click();
  await said(page).waitFor();
  await whole(page);
  await answer(page);
  await row(page, "Tone").getByText("Nothing was changed.").waitFor();
  assert.equal(await said(page).count(), 0);
  assert.deepEqual(faults, []);
});

test("it's said for a sound that's dropped on a track that has one", async () => {
  const { page, faults } = await open();
  await holds(page);
  const from = (await row(page, "Tone").locator(".name").boundingBox())!, to = (await page.locator("[data-track-name]").filter({ hasText: "Bass" }).first().boundingBox())!;
  await page.mouse.move(from.x + 5, from.y + 5);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 8 });
  await page.mouse.up();
  await said(page).waitFor();
  assert.equal(await row(page, "Tone").locator(".matching").count(), 1);
  await answer(page);
  await gone(page);
  assert.deepEqual(faults, []);
});

test("it's said for a saved rack, and for a sound from a folder once it's read", async () => {
  const racks = await open("savedracks", 1080);
  await pretend(racks.page, (p) => { p.keepsFiles = true; });
  await fold(racks.page, "Instruments", "Effects");
  const rack = racks.page.locator("#sound-rack-3");
  await rack.click({ button: "right" });
  await racks.page.getByRole("menuitem", { name: "Use on Bass" }).click();
  await said(racks.page).waitFor();
  assert.ok((await after(racks.page))! >= 500);
  await whole(racks.page);
  await rack.getByRole("button", { name: "Cancel adding Growl" }).click();
  await gone(racks.page);
  assert.deepEqual(racks.faults, []);

  const { page, faults } = await open("folders", 1080);
  await half(page, "Files").click();
  await page.locator(".sounds #folder-1 [aria-expanded]").click();
  const sound = page.locator(".sounds li[id^='sound-file-']").first();
  await holds(page);
  await sound.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Use on Bass" }).click();
  await said(page).waitFor();
  assert.equal(await sound.locator(".matching").count(), 1);
  await whole(page);
  await answer(page);
  await gone(page);
  assert.deepEqual(faults, []);
});
