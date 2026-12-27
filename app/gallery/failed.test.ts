// The notice about a box that failed while the song played, wherever the person is, and its way to that box.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Id } from "../link/records.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, says, type Its } from "./pretending.ts";
import { graphOf } from "./wholesong.ts";

const gallery = theGallery();
const notice = (page: Page) => page.locator(".notice", { hasText: /failed\.|starts again/ });
const words = async (page: Page) => (await notice(page).locator("span").first().innerText()).trim();
const FILTER = "Filter on Bass failed. It’s switched off, and the rest plays on.";
const ids = (page: Page, ...names: string[]) => page.evaluate((names) => { const all = (window as unknown as Its).dawai.known().music!.tracks.flatMap((t) => t.nodes); return names.map((name) => all.find((n) => n.name === name)!.id); }, names) as Promise<Id[]>;
const fails = (page: Page, ...ids: Id[]) => page.evaluate((ids) => (window as unknown as Its).pretend.fails(...ids), ids);
const plays = (page: Page) => page.evaluate(() => { const { pretend: p } = window as unknown as Its; p.playback = { ...p.playback, playing: true }; p.say({ is: "playback", playback: p.playback }); });

test("it's told in every view, and Show it goes to the box in Sound", async () => {
  for (const view of ["Song", "Clips", "Sound"]) {
    const { page, faults } = await gallery.open(`view=${view}&pretend=failed`);
    await says(page, "Filter on Bass failed.");
    assert.equal(await words(page), FILTER);
    await page.setViewportSize({ width: 1080, height: 700 });
    await settled(page);
    assert.deepEqual(await problems(page), [], view);
    await notice(page).getByRole("button", { name: "Show it" }).click();
    await page.getByRole("tab", { name: "Sound", selected: true }).first().waitFor();
    const box = page.locator(".graph-main .patch .node.selected", { hasText: "Filter" });
    await box.waitFor();
    assert.match(await box.innerText(), /Failed, switched off/);
    assert.equal(await notice(page).count(), 1, "it's still so");
    assert.deepEqual(faults, []);
  }
});

test("closed, it comes back when a box fails anew, and it goes once none is failed", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=failed"), [filter, saw, pad] = await ids(page, "Filter", "Saw", "Pad") as [Id, Id, Id];
  const close = async () => { await notice(page).getByRole("button", { name: "Close" }).click(); await notice(page).waitFor({ state: "detached" }); };
  await says(page, FILTER);
  await close();
  // It works again, and then the same one fails.
  await fails(page);
  await fails(page, filter);
  await says(page, FILTER);
  await fails(page, filter, saw, pad);
  await says(page, "Filter on Bass and 2 more failed. They’re switched off, and the rest plays on.");
  assert.deepEqual(await notice(page).getByRole("button").allInnerTexts(), ["Show it", "Close"]);
  await page.setViewportSize({ width: 1080, height: 700 });
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await close();
  // One of those it was about runs again: nothing new.
  await fails(page, saw, pad);
  await frames(page);
  assert.equal(await notice(page).count(), 0);
  await fails(page);
  await fails(page, saw);
  await says(page, "Saw on Bass failed. It’s switched off and makes no sound until it’s started again. The rest plays on.");
  // Someone removes the box.
  await page.evaluate((saw) => (window as unknown as Its).pretend.by("a2", { remove: saw }), saw);
  await notice(page).waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("Start it again, from the notice and the box's menu", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=failed");
  await says(page, FILTER);
  // The song is stopped, so it's for the next Play, and this goes by itself.
  await notice(page).getByRole("button", { name: "Restart" }).click();
  await says(page, "Filter starts again with the next Play.");
  assert.equal(await notice(page).count(), 1, "in place of the other");
  await plays(page);
  const [filter] = await ids(page, "Filter") as [Id];
  await fails(page);
  await fails(page, filter);
  await says(page, FILTER);
  const box = (await graphOf(page, "Bass")).locator(".node", { hasText: "Filter" });
  await box.locator("> [data-item]").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Restart" }).click();
  await answered(page);
  await notice(page).waitFor({ state: "detached" });
  assert.doesNotMatch(await box.innerText(), /Failed/);
  assert.deepEqual(faults, []);
});
