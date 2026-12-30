// Folding a device, or all of a track's, in the panel below and in Sound, on the busy track of devices.ts.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { busy } from "./devices.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
const open = (ask = "view=Song&open=bass&tab=sound") => gallery.open(`${ask}&pretend=busytrack`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const device = (page: Page, name: string) => page.locator(".patch [data-box-id] > .node", { has: page.locator("[data-item]", { hasText: name }) }).first();
const arrow = (page: Page, says: string) => page.getByRole("button", { name: says, exact: true });
const knobs = (page: Page, name: string) => device(page, name).locator(".knob").count();
const edits = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length);

test("a folded device is its name, picture and On: by mouse and keyboard, the same in Sound, and remembered", async () => {
  const { page, faults } = await open();
  await arrow(page, "Fold Filter").click();
  await arrow(page, "Unfold Filter").waitFor();
  assert.deepEqual([await knobs(page, "Filter"), await device(page, "Filter").locator(".device-picture").count(), await device(page, "Filter").getByRole("button", { name: "Filter on" }).count()], [0, 1, 1]);
  assert.ok((await knobs(page, "Saw")) > 0, "the others stay as they were");
  // By keyboard: the arrow is reached after the name, and Enter presses it.
  await device(page, "Saw").locator("[data-item]").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await arrow(page, "Unfold Saw").waitFor();
  assert.equal(await knobs(page, "Saw"), 0);
  await clean(page, "two folded");
  await page.keyboard.press("3");
  await page.locator(".graph-main").waitFor();
  await arrow(page, "Unfold Filter").waitFor();
  await arrow(page, "Unfold Saw").waitFor();
  await page.reload();
  await arrow(page, "Unfold Filter").waitFor();
  assert.equal(await edits(page), 0, "nothing of it is in the song");
  // Another name for the song keeps them.
  await pretend(page, (p) => p.by("a2", { set: "song", field: "name", now: "Another name" }));
  await settled(page);
  await arrow(page, "Unfold Filter").waitFor();
  // Under the new name only. A reload would bring the made-up song back under its old one.
  assert.deepEqual(await page.evaluate(() => Object.keys(JSON.parse(localStorage.getItem("dawai.folds")!))), ["Another name"]);
  assert.deepEqual(faults, []);
});

test("\"Fold all\" folds the track's devices, then says \"Unfold all\", and a device's menu has Fold", async () => {
  const { page, faults } = await open();
  await page.getByRole("button", { name: "Fold all", exact: true }).click();
  await page.getByRole("button", { name: "Unfold all", exact: true }).waitFor();
  assert.equal(await page.locator(".patch .node .knob").count(), 0);
  await clean(page, "all folded");
  await device(page, "Echo").locator("[data-item]").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Unfold", exact: true }).click();
  await arrow(page, "Fold Echo").waitFor();
  await page.getByRole("button", { name: "Fold all", exact: true }).click();
  await page.getByRole("button", { name: "Unfold all", exact: true }).click();
  await arrow(page, "Fold Saw").waitFor();
  assert.ok((await knobs(page, "Echo")) > 0);
  assert.deepEqual(faults, []);
});

test("folded devices show their knobs while something is picked, and there's no arrow zoomed out", async () => {
  const { page, faults } = await open();
  await page.getByRole("button", { name: "Fold all", exact: true }).click();
  await arrow(page, "Unfold Filter").waitFor();
  await device(page, "LFO").locator("[data-item]").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Map to…" }).click();
  await page.locator(".about-bar.ask").waitFor();
  await device(page, "Filter").locator(".knob").first().waitFor();
  await page.keyboard.press("Escape");
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  assert.equal(await knobs(page, "Filter"), 0);
  await page.getByRole("button", { name: "Zoom out" }).click();
  await settled(page);
  assert.deepEqual([await page.locator(".patch .node-fold").count(), await page.getByRole("button", { name: /^(Fold|Unfold) all$/ }).count()], [0, 0]);
  assert.deepEqual(faults, []);
});

test("a song with no name keeps its folds only while it's open, and takes them along to its name", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", { set: "song", field: "name", now: "Untitled" }));
  await arrow(page, "Fold Filter").click();
  await arrow(page, "Unfold Filter").waitFor();
  assert.equal(await page.evaluate(() => localStorage.getItem("dawai.folds")), "{}");
  await pretend(page, (p) => p.by("a2", { set: "song", field: "name", now: "Night drive" }));
  await page.waitForFunction(() => localStorage.getItem("dawai.folds")?.includes("Night drive"));
  await arrow(page, "Unfold Filter").waitFor();
  assert.deepEqual(faults, []);
});

test("a fault in dawai leaves what's remembered", async () => {
  const { page, faults } = await open();
  await arrow(page, "Fold Filter").click();
  await arrow(page, "Unfold Filter").waitFor();
  const stored = () => page.evaluate(() => localStorage.getItem("dawai.folds"));
  const before = await stored();
  await pretend(page, (p) => p.say({ is: "fault", wrong: "The song has stopped", fix: "Open dawai again" }));
  await device(page, "Filter").waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await stored(), before);
  assert.deepEqual(faults, []);
});

test("a track with one device has no \"Fold all\"", async () => {
  const { page, faults } = await open();
  await arrow(page, "Fold Saw").waitFor();
  const gone = busy().song.filter((t) => t.kind === "node" && t.in === busy().bass && t.name !== "Saw").map((t) => t.id);
  await page.evaluate((ids) => (window as unknown as Its).pretend.by("a2", ...ids.map((id) => ({ remove: id }))), gone);
  await answered(page);
  await device(page, "Filter").waitFor({ state: "detached" });
  assert.equal(await page.getByRole("button", { name: "Fold all", exact: true }).count(), 0);
  assert.equal(await arrow(page, "Fold Saw").count(), 1);
  assert.deepEqual(faults, []);
});
