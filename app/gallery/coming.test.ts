// What an agent has added for a later bar has a dashed edge until it can be heard, and then none.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, pretend } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const open = async (view: string, more = "") => { const it = await gallery.open(`view=${view}&pretend=coming${more}`); await it.page.locator(".coming").first().waitFor(); await answered(it.page); return it; };
const dashed = (page: Page, css: string) => page.locator(css).evaluateAll((all) => all.map((e) => getComputedStyle(e).outlineStyle));
/** Everything lands, or is cancelled: either way its line goes. */
const lands = async (page: Page) => { await pretend(page, (p) => p.lands()); await page.waitForFunction(() => !document.querySelector(".coming")); await settled(page); };

test("in Song a new track and its clip are dashed, and it says so. The track that goes keeps its words", async () => {
  const { page, faults } = await open("Song"), rain = page.locator(".song-track.coming");
  assert.deepEqual([await rain.count(), await dashed(page, ".song-track.coming"), await rain.locator(".goes-words").count()], [1, ["dashed"], 0]);
  await rain.getByRole("button", { name: "Rain, waiting to land", exact: true }).waitFor();
  await page.getByRole("img", { name: /^Rain on the timeline: Drizzle: waiting to land/ }).waitFor();
  assert.equal(await page.locator(".song-track.leaving .goes-words").innerText(), "Goes at bar 20");
  assert.deepEqual(await problems(page), []);
  await lands(page);
  assert.equal(await page.locator(".song-track", { hasText: "Rain" }).count(), 1);
  await page.getByRole("img", { name: /^Rain on the timeline: Drizzle(?!: waiting)/ }).waitFor();
  assert.deepEqual(faults, []);
});

test("in Clips a new clip's tile is dashed without words, beside one whose launch waits", async () => {
  const { page, faults } = await open("Clips"), fill = page.getByRole("button", { name: "Fill, Drums, waiting to land" });
  await fill.waitFor();
  assert.deepEqual([await fill.evaluate((e) => getComputedStyle(e).outlineStyle), await fill.locator(".state").count()], ["dashed", 0]);
  assert.deepEqual(await dashed(page, ".strip.coming, .names .coming"), ["dashed", "dashed"]);
  await page.getByRole("button", { name: /^Drizzle, Rain, waiting to land/ }).waitFor();
  assert.equal(await page.getByRole("button", { name: /^Four chords, Chords, .*asked for by Moss/ }).locator(".state").count(), 1);
  assert.deepEqual(await problems(page), []);
  await lands(page);
  assert.equal(await page.getByRole("button", { name: /^Fill, Drums/ }).evaluate((e) => getComputedStyle(e).outlineStyle), "none");
  assert.deepEqual(faults, []);
});

test("in Sound a new box is dashed and says its bar, in the row and in the tab", async () => {
  const { page, faults } = await open("Sound"), row = page.locator(".song-card .node.coming"), tab = page.locator(".graph-main .patch .node.coming");
  for (const box of [tab, row]) {
    if (box === row) await wholeSong(page);
    await box.waitFor();
    assert.match(await box.innerText(), /Echo[\s\S]*bar 20/);
    assert.equal(await box.evaluate((e) => getComputedStyle(e).outlineStyle), "dashed");
  }
  assert.deepEqual(await dashed(page, ".song-card.coming"), ["dashed"]);
  // Pointed at, nothing of the button may cover the dashes.
  await row.hover();
  assert.equal(await row.locator("button").first().evaluate((e) => getComputedStyle(e).backgroundColor), "rgba(0, 0, 0, 0)");
  // Another track is chosen for this: beside the chosen one's mark, the check can't read a name as short as "Pad".
  await page.getByRole("button", { name: /^Rain, waiting to land/ }).click();
  await answered(page);
  assert.deepEqual(await problems(page), []);
  await lands(page);
  await wholeSong(page); // Rain’s name went to its graph
  assert.equal(await page.locator(".song-card .node", { hasText: "Echo" }).count(), 1);
  assert.deepEqual(faults, []);
});
