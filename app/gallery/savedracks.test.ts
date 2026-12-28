// Racks saved for every song, in the browser, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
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

/** The steps that were sent, and the racks that were asked for. */
const steps = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes.flatMap((m) => ("steps" in m ? m.steps : [])) as { do?: string; id?: string; after?: string; saved?: number; to?: string; instead?: boolean }[]);
const brought = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.broughtRacks.map((h) => ({ saved: h.saved, instead: h.instead })));
const openRacks = async (view: string) => {
  const opened = await gallery.open(`view=${view}&pretend=savedracks`), { page } = opened;
  await showBrowser(page);
  await racksTab(page).click();
  await row(page, 3).waitFor();
  return opened;
};
/** Chooses the row and presses a button on it. */
const press = async (page: Page, saved: number, button: string | RegExp) => {
  await row(page, saved).locator(".name").click();
  await row(page, saved).getByRole("button", { name: button }).click();
};

test("Use has dawai bring it for the track, and one edit puts it in place of the sound", async () => {
  const { page, faults } = await openRacks("Song");
  await press(page, 3, "Use Growl on Bass");
  await says(page, /Bass now plays Growl/);
  assert.deepEqual(await brought(page), [{ saved: 3, instead: ids.bass }]);
  assert.deepEqual(await steps(page), [{ do: "add_sound", saved: 3, as: "?new", to: ids.bass, instead: true }]);
  assert.deepEqual(faults, []);
});

test("its row says Adding… and Cancel sends nothing, and why one didn't come stands under it", async () => {
  const { page, faults } = await openRacks("Song");
  await pretend(page, (p) => { p.keepsFiles = true; });
  await press(page, 4, "Add Wide echo");
  await row(page, 4).filter({ hasText: "Adding…" }).waitFor();
  assert.deepEqual(await problems(page), []);
  await row(page, 4).getByRole("button", { name: "Cancel adding Wide echo" }).click();
  await row(page, 4).filter({ hasText: "Delay, Width" }).waitFor();
  assert.deepEqual(await steps(page), []);
  await pretend(page, (p) => { p.keepsFiles = false; p.aboutFile = { is: "no", version: p.version, why: "failed", wrong: "The sound couldn't be measured", fix: "Try again" }; });
  await press(page, 4, "Add Wide echo");
  await row(page, 4).locator(".refusal", { hasText: "The sound couldn’t be measured. Try again. Nothing was added." }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await steps(page), []);
  assert.deepEqual(faults, []);
});

const ghost = (page: Page) => page.locator(".move-ghost");
/** Takes hold of a rack's row and holds it over another thing. */
const hold = async (page: Page, saved: number, over: Locator, side = 0.5) => {
  await row(page, saved).evaluate((e) => e.scrollIntoView({ block: "center" }));
  const from = (await row(page, saved).boundingBox())!;
  await page.mouse.move(from.x + 30, from.y + from.height / 2);
  await page.mouse.down();
  const to = (await over.boundingBox())!;
  await page.mouse.move(to.x + to.width * side, to.y + to.height / 2, { steps: 4 });
  await ghost(page).waitFor();
};
const letGo = async (page: Page) => { await page.keyboard.press("Escape"); await page.mouse.up(); };

test("a rack held over the song says where it would go, and a drop between two devices puts it there", async () => {
  const { page, faults } = await openRacks("Sound");
  const master = page.getByRole("button", { name: /^Master/ }).first(), add = page.getByRole("button", { name: "Add a track" }).or(page.getByRole("button", { name: "+ Track" })).first();
  await hold(page, 4, add);
  assert.match(await ghost(page).innerText(), /Effects need a track/);
  await letGo(page);
  await hold(page, 3, add);
  assert.match(await ghost(page).innerText(), /New track/);
  await letGo(page);
  await hold(page, 3, master);
  assert.match(await ghost(page).innerText(), /Only effects can go on Master/);
  await letGo(page);
  await hold(page, 4, master);
  assert.match(await ghost(page).innerText(), /To Master/);
  await letGo(page);
  // Its sound is in the rack now: the whole rack goes.
  await pretend(page, (p) => { const saw = [...p.song.values()].find((t) => t.kind === "node" && t.is === "saw")!, rack = [...p.song.values()].find((t) => t.kind === "rack")!; p.by("a2", { set: saw.id, field: "rack", now: rack.id }); });
  await hold(page, 3, page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Bass", exact: true }));
  await ghost(page).filter({ hasText: "Replaces Growl on Bass" }).waitFor();
  await letGo(page);
  await pretend(page, (p) => { const saw = [...p.song.values()].find((t) => t.kind === "node" && t.is === "saw")!; p.by("a2", { set: saw.id, field: "rack" }); });
  assert.deepEqual(await steps(page), [], "nothing is sent while it's held, or let go with Escape");
  // Before the Filter, so after the Saw.
  const filter = page.locator(`.patch [data-part="chain"][data-box-id="${ids.filter}"] > .node`), saw = await pretend(page, (p) => [...p.song.values()].find((t) => t.kind === "node" && t.is === "saw")!.id);
  await hold(page, 4, filter, 0.1);
  await page.locator(".move-line").waitFor();
  assert.match(await ghost(page).innerText(), /To Bass/);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await steps(page), [{ do: "add_sound", saved: 4, as: "?new", to: ids.bass }, { do: "move_rack", id: "?new", after: saw }]);
  assert.deepEqual(faults, []);
});
