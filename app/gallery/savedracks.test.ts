// Racks saved for every song, in the browser, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { racked } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, fold, half, heading, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = racked();
const row = (page: Page, saved: number) => page.locator(`#sound-rack-${saved}`);
/** It may be shut, as in a window that someone has used. */
const showBrowser = async (page: Page) => { if (!(await page.locator(".sounds").count())) await page.getByRole("button", { name: "Browser", exact: true }).click(); };
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is));
/** The racks alone, with what's above them folded away. */
const racksAlone = async (page: Page) => { await fold(page, "Instruments", "Effects"); await row(page, 3).waitFor(); };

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
  assert.equal(await half(page, "Devices").getAttribute("aria-checked"), "true");
  assert.equal(await heading(page, "Racks").getAttribute("aria-expanded"), "true");
  assert.equal(await row(page, 10).locator("[data-chosen]").count(), 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("under Racks they stand by kind and name, and a search finds one by what's inside", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=savedracks");
  await showBrowser(page);
  await racksAlone(page);
  // Instruments first, then effects, each by name, and those that can't be used last.
  const ids = await page.locator(".sounds li[id^='sound-rack-']").evaluateAll((all) => all.map((e) => Number(e.id.slice("sound-rack-".length))));
  assert.deepEqual(ids.slice(-2).sort(), [8, 9]);
  assert.match(await row(page, 4).innerText(), /Wide echo\s*Delay, Width.*by Moss/s);
  assert.match(await row(page, 8).innerText(), /Needs a newer dawai/);
  assert.match(await row(page, 9).innerText(), /Can’t be read/);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("searchbox", { name: "Search everything" }).fill("lfo");
  await row(page, 5).filter({ hasText: "Effect rack · LFO, Speed" }).waitFor();
  assert.equal(await row(page, 3).count(), 0);
  // Who saved it stands under the name in a search too, not under the icon.
  await page.getByRole("searchbox", { name: "Search everything" }).fill("wide");
  const left = async (what: string) => (await row(page, 4).locator(what).boundingBox())!.x;
  await row(page, 4).filter({ hasText: "Effect rack" }).waitFor();
  assert.equal(await left(".by"), await left(".name"));
  await page.getByRole("searchbox", { name: "Search everything" }).fill("");
  await pretend(page, (p) => p.racksSaved([]));
  await page.locator(".sounds").getByText("Right-click a rack to save it here.").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("while dawai doesn't show saved racks, the browser has no Racks", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await showBrowser(page);
  await heading(page, "Effects").waitFor();
  assert.equal(await heading(page, "Racks").count(), 0);
  assert.deepEqual(faults, []);
});

test("Remove takes it out at once, and Undo in the notice puts it back", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=savedracks");
  await showBrowser(page);
  await racksAlone(page);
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
  await racksAlone(page);
  return opened;
};
/** Chooses the row and presses a button on it. */
const press = async (page: Page, saved: number, button: string | RegExp) => {
  await row(page, saved).locator(".name").click();
  await row(page, saved).getByRole("button", { name: button }).click();
};

test("Use has dawai bring it for the track, and one edit puts it in place of the sound", async () => {
  const { page, faults } = await openRacks("Song");
  // Its row has no Use, so the name has its room.
  await row(page, 3).locator(".name").click();
  assert.deepEqual(await row(page, 3).getByRole("button").allInnerTexts(), ["Add", "⋯"]);
  await row(page, 3).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Use on Bass" }).click();
  await says(page, /Bass now plays Growl/);
  assert.deepEqual(await brought(page), [{ saved: 3, instead: ids.bass }]);
  assert.deepEqual(await steps(page), [{ do: "add_sound", saved: 3, as: "?new", to: ids.bass, instead: true }]);
  assert.deepEqual(faults, []);
});

/** Whether all of it is shown. */
const whole = (page: Page, saved: number, what: string) => row(page, saved).locator(what).evaluate((e) => e.scrollWidth <= e.clientWidth);

test("in a narrow browser what's inside and who saved it give way before a rack's name", async () => {
  const { page, faults } = await openRacks("Song");
  await page.setViewportSize({ width: 1080, height: 600 });
  await row(page, 4).locator(".name").click();
  await settled(page);
  assert.ok(await whole(page, 4, ".name"), "“Wide echo” is whole");
  assert.deepEqual(await problems(page), []);
  // Also while it plays, in either window.
  await pretend(page, (p) => p.racksSaved([{ saved: 3, name: "Low growl", by: "Moss", sort: "instrument", holds: ["Saw", "Filter"] }]));
  await row(page, 3).locator(".name").click();
  await row(page, 3).locator(".says", { hasText: "Playing" }).waitFor();
  for (const size of [{ width: 1080, height: 600 }, { width: 1440, height: 900 }]) {
    await page.setViewportSize(size);
    await settled(page);
    assert.ok(await whole(page, 3, ".name"), `“Low growl” is whole at ${size.width}`);
  }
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
  // Its whole line goes in: a rack is one run of devices.
  await page.evaluate(({ saw, filter, growl }) => { for (const set of [saw, filter]) (window as unknown as Its).pretend.by("a2", { set, field: "rack", now: growl }); }, ids);
  await hold(page, 3, page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Bass", exact: true }));
  await ghost(page).filter({ hasText: "Replaces Growl on Bass" }).waitFor();
  await letGo(page);
  await page.evaluate(({ saw, filter }) => { for (const set of [saw, filter]) (window as unknown as Its).pretend.by("a2", { set, field: "rack" }); }, ids);
  assert.deepEqual(await steps(page), [], "nothing is sent while it's held, or let go with Escape");
  // Before the Filter, so after the Saw.
  const filter = page.locator(`.patch [data-part="chain"][data-box-id="${ids.filter}"] > .node`);
  await hold(page, 4, filter, 0.1);
  await page.locator(".move-line").waitFor();
  assert.match(await ghost(page).innerText(), /To Bass/);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await steps(page), [{ do: "add_sound", saved: 4, as: "?new", to: ids.bass }, { do: "move_rack", id: "?new", after: ids.saw }]);
  assert.deepEqual(faults, []);
});

const heard = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "try_sound" ? [m.saved] : [])));

test("a press on an instrument rack plays it for as long as its waveform says, and one of effects is only chosen", async () => {
  const { page, faults } = await openRacks("Song");
  await row(page, 4).locator(".name").click();
  await row(page, 3).locator(".name").click();
  await row(page, 3).locator(".says", { hasText: "Playing" }).waitFor();
  await answered(page);
  assert.deepEqual(await heard(page), [3]);
  const said = (await row(page, 3).locator(".says").boundingBox())!, add = (await row(page, 3).getByRole("button", { name: "Add Growl" }).boundingBox())!;
  assert.ok(said.x + said.width <= add.x, "“Playing” is whole, left of the buttons");
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => {
    const note = p.heard.flatMap((m) => (m.is === "try_sound" ? [m.note] : [])).at(-1)!;
    p.say({ is: "waveform", note, seconds: 1.5, parts: Array.from({ length: 120 }, (_, i) => 1 - i / 130) });
  });
  await page.locator(".sounds-foot.shows", { hasText: "Growl" }).waitFor();
  await row(page, 3).locator(".says").waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("Rename in the row's menu: a taken name is refused under the row, and a free one is its name", async () => {
  const { page, faults } = await openRacks("Song");
  await row(page, 4).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  const field = page.getByRole("textbox", { name: "Name of Wide echo" });
  await field.fill("growl");
  await field.press("Enter");
  await row(page, 4).getByRole("alert").filter({ hasText: /^“Growl” is taken already\.$/ }).waitFor();
  // `problems` takes the keyboard out of the field, which closes it.
  assert.deepEqual(await problems(page), []);
  await field.waitFor({ state: "detached" });
  await row(page, 4).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await field.fill("Slap");
  await field.press("Enter");
  await field.waitFor({ state: "detached" });
  await page.waitForFunction(() => document.activeElement?.id === "sound-rack-4");
  assert.match(await row(page, 4).innerText(), /Slap/);
  // Not for one that can't be read.
  await row(page, 9).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove" }).waitFor();
  assert.equal(await page.getByRole("menuitem", { name: "Rename" }).count(), 0);
  assert.deepEqual(faults, []);
});

test("Replace in the notice puts the new one in the old one's place, and Undo gives both back their names", async () => {
  const { page, faults } = await gallery.open(`view=Sound&pretend=savedracks`);
  await showBrowser(page);
  await fold(page, "Instruments", "Effects");
  await page.locator(`section[data-rack][data-box-id="${ids.growl}"] .rack-name`).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Save to browser" }).click();
  await says(page, "Growl was there already.");
  const notice = page.locator(".notice", { hasText: "Saved as Growl 2" });
  assert.deepEqual(await notice.getByRole("button", { name: /Replace|Show it/ }).allInnerTexts(), ["Replace", "Show it"]);
  await notice.getByRole("button", { name: "Replace" }).click();
  await says(page, "Replaced Growl in the browser.");
  await row(page, 3).waitFor({ state: "detached" });
  assert.match(await row(page, 10).innerText(), /^Growl\n/);
  // Before `problems`, which closes a notice.
  await page.locator(".notice", { hasText: "Replaced Growl" }).getByRole("button", { name: "Undo" }).click();
  await row(page, 3).waitFor();
  assert.match(await row(page, 10).innerText(), /Growl 2/);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("from a dawai that can't change racks there's no Rename, and a press only chooses", async () => {
  const { page, faults } = await openRacks("Song");
  await pretend(page, (p) => { p.takes = p.takes.filter((t) => t !== "change_racks"); p.cut(); });
  await page.waitForFunction(() => !(window as unknown as Its).dawai.known().takes.has("change_racks") && (window as unknown as Its).dawai.known().state === "on");
  await row(page, 3).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove" }).waitFor();
  assert.equal(await page.getByRole("menuitem", { name: "Rename" }).count(), 0);
  await page.keyboard.press("Escape");
  await row(page, 3).locator(".name").click();
  await row(page, 3).locator("[data-chosen]").waitFor({ state: "attached" });
  assert.deepEqual(await heard(page), []);
  assert.deepEqual(faults, []);
});
